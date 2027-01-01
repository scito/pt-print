// SPDX-License-Identifier: GPL-3.0-only
//! Print session (NFR-13, Ref. 1, 2.1, 5; FR-USB-02, FR-USB-03, FR-PRN-01…04, FR-STS-02).
//!
//! [`Session::start`] sends invalidate + initialize once per job. A [`Session`] can request the
//! status and print a page. [`Session::print_page`] returns a [`Printing`] that borrows the
//! session mutably: while a page is printing, no other command (not even a status request) can be
//! sent, as the reference requires (Ref. 1 note); the borrow checker enforces it. The page ends
//! with [`Printing::wait_completed`] (reference models, E22) or [`Printing::without_waiting`]
//! (models without reference over USB, E12, or with `--chain`, Q-118).
//!
//! Two protocol profiles exist: the reference profile for PT-P710BT and PT-P750W (control codes in
//! the order of Ref. 2.1) and the profile by device flags for all other models (C version,
//! FR-PRN-02).

use std::time::Duration;

use crate::command::{
    ADVANCED_HALF_CUT, ADVANCED_HIGH_RESOLUTION, ADVANCED_NO_CHAIN, Command,
    MEDIA_TYPE_HIGH_RESOLUTION, MODE_AUTO_CUT, PI_RECOVER, PI_WIDTH,
};
use crate::device::{DeviceFlags, DeviceInfo, Profile};
use crate::raster::{self, RasterImage};
use crate::status::{STATUS_LEN, Status, StatusError, StatusKind, StopReason, phase_type};
use crate::{Clock, Transport, TransportError};

/// Read timeout of one status poll (FR-USB-03, E10).
pub const STATUS_POLL: Duration = Duration::from_millis(100);
/// Wait for the status that `P7` models send after `ESC i a` (C version, FR-PRN-02 step 4).
pub const P700_STATUS_FLUSH: Duration = Duration::from_secs(1);
/// Longest wait for each status message while printing, besides the time that the page takes
/// (FR-STS-02).
pub const COMPLETION_TIMEOUT: Duration = Duration::from_secs(30);
/// Tape per second that a printer prints at least, for the longest wait (FR-STS-02).
const SLOWEST_MM_PER_S: u64 = 10;

/// Margin before and after a page in dots along the tape without `--margin`: the minimum of
/// Ref. 2.3.3 (2 mm at 180 dpi) and the default of the printer, also with high resolution (1 mm
/// at 360 dpi; device tests M1, H2, J1H).
pub const DEFAULT_MARGIN_DOTS: u16 = 14;

/// Receives what goes over the wire, for `--debug` output and tests.
pub trait Observer {
    /// Bytes of one write.
    fn sent(&mut self, _bytes: &[u8]) {}
    /// A valid status reply was read.
    fn received(&mut self, _status: &Status) {}
    /// Bytes read and dropped (status after `ESC i a` of `P7` models).
    fn discarded(&mut self, _bytes: &[u8]) {}
}

/// An [`Observer`] that ignores everything.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoObserver;

impl Observer for NoObserver {}

impl<O: Observer + ?Sized> Observer for &mut O {
    fn sent(&mut self, bytes: &[u8]) {
        (**self).sent(bytes);
    }

    fn received(&mut self, status: &Status) {
        (**self).received(status);
    }

    fn discarded(&mut self, bytes: &[u8]) {
        (**self).discarded(bytes);
    }
}

/// Why no status reply could be read (FR-USB-03). The CLI adds `ptouch_getstatus() failed`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StatusReadError {
    /// No reply within `timeout · 10` polls.
    #[error("timeout ({0} sec) while waiting for status response")]
    Timeout(u32),
    /// 16 bytes: raw dump, then the length error.
    #[error("got only 16 bytes... wondering what they are:\n{}read error: got 16 instead of 32 bytes", crate::status::raw_dump(.0))]
    Short16(Vec<u8>),
    /// Another length.
    #[error("read error: got {0} instead of 32 bytes")]
    WrongLength(usize),
    /// Header not `80 20`: raw dump, one more read to flush.
    #[error("strange status:\n{}trying to flush junk\n{}", crate::status::raw_dump(.raw), flush_text(.flushed))]
    InvalidHeader {
        /// The bytes read.
        raw: Vec<u8>,
        /// Result of the flushing read.
        flushed: Result<usize, TransportError>,
    },
    /// Reading failed.
    #[error("read error: {0}")]
    Transport(TransportError),
}

fn flush_text(flushed: &Result<usize, TransportError>) -> String {
    match flushed {
        Ok(count) => format!("got another {count} bytes. now try again"),
        Err(error) => format!("read error: {error}"),
    }
}

/// Errors while sending a page or waiting for it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PrintError {
    /// The image is higher than the tape (FR-PRN-02 step 1); nothing was sent.
    #[error(
        "image is too large ({length}px x {height}px)\nmaximum printing width for this tape is {tape_px}px"
    )]
    ImageTooLarge {
        /// Label length.
        length: u32,
        /// Image height.
        height: u32,
        /// Printable pixels of the tape.
        tape_px: u32,
    },
    /// Writing failed.
    #[error("write error: {0}")]
    Write(TransportError),
    /// Reading a status while printing failed.
    #[error("read error: {0}")]
    Read(TransportError),
    /// A status while printing had the wrong length or header (FR-STS-02).
    #[error(transparent)]
    BadStatus(#[from] StatusError),
    /// The status ends the job (FR-STS-01).
    #[error(transparent)]
    Status(#[from] StopReason),
    /// An error that was read before the page was sent (FR-PRN-02 step 4): it comes from the page
    /// before, if that was not waited for.
    #[error(transparent)]
    BeforePage(StopReason),
    /// No status within [`COMPLETION_TIMEOUT`] and the time for the page (FR-STS-02).
    #[error("timeout while waiting for printing to complete")]
    Timeout,
}

/// When the printer cuts by itself, besides the end of a page with `1A` (Ref. 4 "ESC i M").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AutoCut {
    /// Nothing is sent. The printer then cuts at the end of a job without chain printing, but
    /// neither before nor between its pages (not in the reference; device tests C0, U4, E19).
    #[default]
    Unset,
    /// Not at all: `ESC i M 00` (Q-255).
    Off,
    /// After every page, and before the first one (E19): `ESC i M`.
    EveryPage,
    /// After this many pages: `ESC i M` and `ESC i A` (Ref-P900, Ref-E5 4 "ESC i A").
    EachNth(u8),
}

impl AutoCut {
    /// The commands for it, sent in every page.
    fn commands(self) -> Vec<Command> {
        let auto_cut = Command::VariousMode(MODE_AUTO_CUT);
        match self {
            Self::Unset => Vec::new(),
            Self::Off => vec![Command::VariousMode(0)],
            Self::EveryPage => vec![auto_cut],
            Self::EachNth(pages) => vec![auto_cut, Command::CutEach(pages)],
        }
    }
}

/// What all pages of a print job have in common.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // independent switches of the protocol
pub struct PageSettings {
    /// Printable pixels of the tape (FR-USB-03).
    pub tape_px: u32,
    /// Media type from the status before the job (status byte 11).
    pub media_type: u8,
    /// Media width in mm from the status before the job (status byte 10).
    pub width_mm: u8,
    /// `--chain`: `ESC i K` without bit 3, or the chain command of the PT-D460BT family
    /// (FR-PRN-02 step 8).
    pub chain: bool,
    /// When the printer cuts by itself, already checked against the device (FR-PRN-03,
    /// FR-OUT-05).
    pub auto_cut: AutoCut,
    /// `--margin` in dots; only sent with the reference profile (FR-PRN-05), which gets
    /// [`DEFAULT_MARGIN_DOTS`] without it, except with high resolution.
    pub margin_dots: Option<u16>,
    /// `--high-resolution`, already checked against the device (FR-PRN-07): `ESC i K` with
    /// bit 6; the image has twice the raster lines.
    pub high_resolution: bool,
    /// `--halfcut`, already checked against the device (FR-PRN-09): `ESC i K` with bit 2.
    pub half_cut: bool,
    /// `--compress`, already checked against the profile (FR-PRN-08): `4D 02`, compressed lines
    /// and `5A` for empty ones. Ignored by the flags profile.
    pub compress: bool,
}

/// One page to print.
#[derive(Debug, Clone, Copy)]
pub struct Page<'i> {
    /// The label.
    pub image: &'i RasterImage,
    /// First page of the job (`ESC i z` n9, Ref. 4).
    pub first: bool,
    /// The job goes on after it, or `--chain` on models without reference: end with `0C` instead
    /// of `1A` (FR-PRN-04, FR-OUT-03).
    pub continued: bool,
    /// The same for all pages of the job.
    pub settings: PageSettings,
}

impl PageSettings {
    /// `ESC i K` with high resolution (bit 6), half cut (bit 2) and, without `--chain`, no chain
    /// printing (bit 3) (Ref. 4 "ESC i K"; FR-PRN-02 step 8, FR-PRN-07, FR-PRN-09).
    fn advanced_mode(self) -> Command {
        let bit = |given: bool, bit: u8| if given { bit } else { 0 };
        Command::AdvancedMode(
            bit(self.high_resolution, ADVANCED_HIGH_RESOLUTION)
                | bit(self.half_cut, ADVANCED_HALF_CUT)
                | bit(!self.chain, ADVANCED_NO_CHAIN),
        )
    }

    /// The margin of `ESC i d` for the reference profile (Ref. 2.1, 2.3.3; Q-255). None with high
    /// resolution, where the default of the printer is below the minimum of the reference.
    fn margin(self) -> Option<Command> {
        let default = (!self.high_resolution).then_some(DEFAULT_MARGIN_DOTS);
        self.margin_dots.or(default).map(Command::Margin)
    }
}

struct Link<'a, O> {
    transport: &'a mut dyn Transport,
    clock: &'a dyn Clock,
    observer: O,
}

impl<O: Observer> Link<'_, O> {
    fn send(&mut self, command: &Command) -> Result<(), TransportError> {
        let bytes = command.encode();
        self.observer.sent(&bytes);
        self.transport.write(&bytes)
    }

    fn read(&mut self, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        let mut buf = [0u8; STATUS_LEN];
        let count = self.transport.read(&mut buf, timeout)?;
        Ok(buf[..count].to_vec())
    }

    /// `P7` models answer raster mode with a status (C version): reads and drops it, with the
    /// messages of a page before that was not waited for.
    ///
    /// # Errors
    /// An error that one of them reports (Q-265). What cannot be read is none.
    fn drop_statuses(&mut self) -> Result<(), StopReason> {
        let deadline = self.deadline(Some(P700_STATUS_FLUSH));
        while let Ok(Some(bytes)) = self.read_until(deadline) {
            self.observer.discarded(&bytes);
            let Ok(status) = Status::parse(&bytes) else {
                continue;
            };
            if let Some(error) = status.reported_error() {
                return Err(error);
            }
            if status.kind() == StatusKind::Reply {
                break;
            }
        }
        Ok(())
    }

    /// The time on the clock after `limit`; `None` without a limit.
    fn deadline(&self, limit: Option<Duration>) -> Option<Duration> {
        limit.map(|limit| self.clock.now() + limit)
    }

    /// Polls until a status arrives or the `deadline` has passed (`None`: waits without a limit).
    fn read_until(
        &mut self,
        deadline: Option<Duration>,
    ) -> Result<Option<Vec<u8>>, TransportError> {
        loop {
            match self.read(STATUS_POLL) {
                Ok(bytes) => return Ok(Some(bytes)),
                Err(TransportError::Timeout) => {
                    if deadline.is_some_and(|deadline| self.clock.now() >= deadline) {
                        return Ok(None);
                    }
                }
                Err(error) => return Err(error),
            }
        }
    }
}

/// An open print job on one printer; see the module documentation.
pub struct Session<'a, O = NoObserver> {
    link: Link<'a, O>,
    device: DeviceInfo,
}

impl<O> std::fmt::Debug for Session<'_, O> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("device", &self.device.name)
            .field("profile", &self.device.profile)
            .finish_non_exhaustive()
    }
}

impl<'a, O: Observer> Session<'a, O> {
    /// Starts a job: sends invalidate + initialize as one packet (FR-USB-02).
    ///
    /// The second value is the write error, if any; the C version only reports it and goes on.
    pub fn start(
        transport: &'a mut dyn Transport,
        clock: &'a dyn Clock,
        observer: O,
        device: DeviceInfo,
    ) -> (Self, Option<TransportError>) {
        let mut link = Link {
            transport,
            clock,
            observer,
        };
        let error = link.send(&Command::InvalidateAndInitialize).err();
        (Self { link, device }, error)
    }

    /// The device of this session.
    pub fn device(&self) -> &DeviceInfo {
        &self.device
    }

    /// What was observed so far.
    pub fn observer(&mut self) -> &mut O {
        &mut self.link.observer
    }

    /// Requests the status and reads the reply (FR-USB-03, Ref. 4 "ESC i S").
    ///
    /// Polls every 100 ms; gives up after `timeout_s · 10` polls without a reply, by the clock
    /// (never with `0`). Notifications and phase changes that arrive before the reply are passed to
    /// the observer and skipped.
    ///
    /// # Errors
    /// [`StatusReadError`].
    pub fn request_status(&mut self, timeout_s: u32) -> Result<Status, StatusReadError> {
        self.link
            .send(&Command::StatusRequest)
            .map_err(StatusReadError::Transport)?;
        let limit = (timeout_s != 0).then(|| Duration::from_secs(timeout_s.into()) + STATUS_POLL);
        let deadline = self.link.deadline(limit);
        loop {
            let bytes = self
                .link
                .read_until(deadline)
                .map_err(StatusReadError::Transport)?
                .ok_or(StatusReadError::Timeout(timeout_s))?;
            match bytes.len() {
                STATUS_LEN => {}
                16 => return Err(StatusReadError::Short16(bytes)),
                other => return Err(StatusReadError::WrongLength(other)),
            }
            let Ok(status) = Status::parse(&bytes) else {
                let flushed = self.link.read(STATUS_POLL).map(|more| more.len());
                return Err(StatusReadError::InvalidHeader {
                    raw: bytes,
                    flushed,
                });
            };
            self.link.observer.received(&status);
            match status.kind() {
                StatusKind::Notification(_) | StatusKind::PhaseChange { .. } => {}
                _ => return Ok(status),
            }
        }
    }

    /// Sends one page: control codes, raster lines, `0C` or `1A`.
    ///
    /// # Errors
    /// [`PrintError::ImageTooLarge`] before anything is sent; [`PrintError::Write`];
    /// [`PrintError::BeforePage`] if a `P7` model reports an error before the page is sent.
    pub fn print_page(&mut self, page: &Page<'_>) -> Result<Printing<'_, 'a, O>, PrintError> {
        let (image, settings) = (page.image, page.settings);
        if image.height() > settings.tape_px {
            return Err(PrintError::ImageTooLarge {
                length: image.length(),
                height: image.height(),
                tape_px: settings.tape_px,
            });
        }
        let flags = self.device.flags;
        let packbits = flags.contains(DeviceFlags::RASTER_PACKBITS);
        let compress = settings.compress && self.device.profile.is_reference();
        for command in self.control_codes(page) {
            self.link.send(&command).map_err(PrintError::Write)?;
            if command == Command::RasterMode
                && self.device.profile == Profile::Flags
                && flags.contains(DeviceFlags::P700_INIT)
            {
                self.link.drop_statuses().map_err(PrintError::BeforePage)?;
            }
        }
        for x in 0..image.length() {
            let line = raster::line(image, x, self.device.max_px, self.device.pin_offset);
            let command = if compress {
                Command::compressed_raster_line(&line)
            } else {
                Command::raster_line(&line, packbits)
            };
            self.link.send(&command).map_err(PrintError::Write)?;
        }
        let end = if page.continued && !flags.contains(DeviceFlags::D460BT_MAGIC) {
            Command::Print
        } else {
            Command::PrintWithFeed
        };
        self.link.send(&end).map_err(PrintError::Write)?;
        let timeout = COMPLETION_TIMEOUT + self.longest_printing(page);
        Ok(Printing {
            session: self,
            timeout,
        })
    }

    /// How long printing `page` takes at most: the printer sends nothing between "printing" and
    /// "printing completed" (FR-STS-02).
    fn longest_printing(&self, page: &Page<'_>) -> Duration {
        let stretch = if page.settings.high_resolution { 2 } else { 1 };
        let dots_per_s = u64::from(self.device.dpi) * stretch * SLOWEST_MM_PER_S * 10 / 254;
        Duration::from_secs(u64::from(page.image.length()) / dots_per_s.max(1))
    }

    fn control_codes(&self, page: &Page<'_>) -> Vec<Command> {
        match self.device.profile {
            Profile::Reference { auto_status } => self.reference_codes(page, auto_status),
            Profile::Flags => self.flags_codes(page),
        }
    }

    /// Ref. 2.1 (2): raster mode, notification, print information, various mode, advanced mode,
    /// margin, compression. E17, E27, E18, E19, FR-PRN-07, FR-PRN-05.
    fn reference_codes(&self, page: &Page<'_>, auto_status: bool) -> Vec<Command> {
        let settings = page.settings;
        let mut commands = Vec::new();
        commands.push(Command::RasterMode);
        if auto_status {
            commands.push(Command::AutoStatusNotification(true));
        }
        commands.push(Command::PrintInformation {
            valid: PI_WIDTH | PI_RECOVER,
            media_type: settings.media_type,
            width_mm: settings.width_mm,
            raster_lines: page.image.length(),
            page: u8::from(!page.first),
        });
        commands.extend(settings.auto_cut.commands());
        commands.push(settings.advanced_mode());
        commands.extend(settings.margin());
        if settings.compress || self.device.flags.contains(DeviceFlags::RASTER_PACKBITS) {
            commands.push(Command::TiffCompression);
        }
        commands
    }

    /// FR-PRN-02 steps 3–8 (C version).
    fn flags_codes(&self, page: &Page<'_>) -> Vec<Command> {
        let (flags, settings) = (self.device.flags, page.settings);
        let mut commands = Vec::new();
        let magic = flags.contains(DeviceFlags::D460BT_MAGIC);
        if flags.contains(DeviceFlags::RASTER_PACKBITS) {
            commands.push(Command::TiffCompression);
        }
        commands.push(if flags.contains(DeviceFlags::P700_INIT) {
            Command::RasterMode
        } else {
            Command::LegacyRasterStart
        });
        if flags.contains(DeviceFlags::USE_INFO_CMD) {
            // Ref-P900, Ref-E5 4 "ESC i z": media type 09 for high resolution.
            let laminated =
                settings.high_resolution && flags.contains(DeviceFlags::HIGH_RESOLUTION_LAMINATED);
            commands.push(Command::PrintInformation {
                valid: 0,
                media_type: if laminated {
                    MEDIA_TYPE_HIGH_RESOLUTION
                } else {
                    0
                },
                width_mm: settings.width_mm,
                raster_lines: page.image.length(),
                page: if magic { 0x02 } else { 0x00 },
            });
        }
        if magic {
            commands.push(Command::D460btMagic);
        }
        commands.extend(settings.auto_cut.commands());
        // FR-PRN-02 step 8: only for these two, as the C version; `ESC i K` replaces the chain
        // command (FR-PRN-07).
        if settings.high_resolution || settings.half_cut {
            commands.push(settings.advanced_mode());
        } else if magic && settings.chain {
            commands.push(Command::D460btChain);
        }
        commands
    }

    /// Starts the next job in the same session: invalidate + initialize (FR-USB-02), e.g. for
    /// the next strip of `--cut-every` (FR-OUT-05, device test A3).
    ///
    /// # Errors
    /// [`PrintError::Write`].
    pub fn next_job(&mut self) -> Result<(), PrintError> {
        self.link
            .send(&Command::InvalidateAndInitialize)
            .map_err(PrintError::Write)
    }

    /// Closes the transport.
    ///
    /// # Errors
    /// [`TransportError`] from closing.
    pub fn close(self) -> Result<(), TransportError> {
        self.link.transport.close()
    }
}

/// A page that was sent and is being printed. Holds the session, so nothing else can be sent.
#[must_use = "wait for the page or end it explicitly"]
pub struct Printing<'s, 'a, O = NoObserver> {
    session: &'s mut Session<'a, O>,
    /// Longest wait for "printing completed" and for each message before it.
    timeout: Duration,
}

impl<O> std::fmt::Debug for Printing<'_, '_, O> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Printing").finish_non_exhaustive()
    }
}

impl<O: Observer> Printing<'_, '_, O> {
    /// Ends the page without waiting (models without reference over USB, E12, or with `--chain`,
    /// Q-118).
    pub fn without_waiting(self) {}

    /// Reads status messages until "printing completed" and the following phase change back to
    /// "receiving" (Ref. 5.1, E22, FR-STS-02). Every message must arrive within
    /// [`COMPLETION_TIMEOUT`] and the time that the page takes; a missing phase change after "printing completed" is not an error.
    ///
    /// # Errors
    /// [`PrintError`] for an error status, "turned off", an invalid status or a timeout.
    pub fn wait_completed(self) -> Result<(), PrintError> {
        let link = &mut self.session.link;
        let mut completed = false;
        loop {
            let limit = if completed {
                COMPLETION_TIMEOUT
            } else {
                self.timeout
            };
            let deadline = link.deadline(Some(limit));
            let Some(bytes) = link.read_until(deadline).map_err(PrintError::Read)? else {
                return if completed {
                    Ok(())
                } else {
                    Err(PrintError::Timeout)
                };
            };
            let status = Status::parse(&bytes)?;
            link.observer.received(&status);
            match status.check()? {
                StatusKind::PrintingCompleted => completed = true,
                StatusKind::PhaseChange {
                    phase_type: phase_type::EDITING,
                    ..
                } if completed => {
                    return Ok(());
                }
                // A reply here can only be a late one (Q-58); skip it like notifications.
                _ => {}
            }
        }
    }
}
