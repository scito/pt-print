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
    ADVANCED_HALF_CUT, ADVANCED_HIGH_RESOLUTION, ADVANCED_NO_CHAIN, Command, Compression,
    MEDIA_TYPE_HIGH_RESOLUTION, MODE_AUTO_CUT, PI_RECOVER, PI_WIDTH,
};
use crate::device::{DeviceFlags, DeviceInfo};
use crate::raster::{self, RasterImage};
use crate::status::{STATUS_LEN, Status, StatusKind, phase_type};
use crate::{Clock, Transport, TransportError};

/// Read timeout of one status poll (FR-USB-03, E10).
pub const STATUS_POLL: Duration = Duration::from_millis(100);
/// Wait for the status that `P7` models send after `ESC i a` (C version, FR-PRN-02 step 4).
pub const P700_STATUS_FLUSH: Duration = Duration::from_secs(1);
/// Longest wait for each status message while printing (FR-STS-02).
pub const COMPLETION_TIMEOUT: Duration = Duration::from_secs(30);

/// Protocol profile of a model (NFR-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// Covered by the Brother reference: control codes per Ref. 2.1, wait for "printing
    /// completed" on every transport (E22).
    Reference {
        /// Send `ESC i ! 00` (PT-P710BT only, E27; Ref. 4 "ESC i !").
        auto_status: bool,
    },
    /// Not covered by the reference: commands by device flags like the C version (FR-PRN-02).
    Flags,
}

impl Profile {
    /// The profile of a device: PT-P710BT and PT-P750W follow the reference (NFR-13).
    pub fn of(device: &DeviceInfo) -> Self {
        match device.name {
            "PT-P710BT" => Self::Reference { auto_status: true },
            "PT-P750W" => Self::Reference { auto_status: false },
            _ => Self::Flags,
        }
    }

    /// Whether the model is covered by the reference (FR-PRN-05: `--margin`, E22: waiting).
    pub fn is_reference(self) -> bool {
        matches!(self, Self::Reference { .. })
    }
}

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
    /// A status while printing had the wrong length or header.
    #[error("read error: got {0} instead of 32 bytes")]
    BadStatus(usize),
    /// Status type `02` (FR-STS-01).
    #[error("{0}")]
    Printer(String),
    /// Status type `04`.
    #[error("printer turned off")]
    TurnedOff,
    /// Unknown status type.
    #[error("invalid status type 0x{0:02x}")]
    InvalidStatusType(u8),
    /// No status within [`COMPLETION_TIMEOUT`] (FR-STS-02).
    #[error("timeout while waiting for printing to complete")]
    Timeout,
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
    /// `--chain` (PT-D460BT family chain command, FR-PRN-02 step 8).
    pub chain: bool,
    /// `--auto-cut` (FR-PRN-03, E19).
    pub precut: bool,
    /// Cut after every page: `ESC i M 40` with the reference profile, regardless of `PC`
    /// (`--copies` > 1, Q-60). Ignored by the flags profile.
    pub auto_cut: bool,
    /// `--cut-every` on models with flag `CA`: auto cut and `ESC i A n` (FR-OUT-05).
    pub cut_each: Option<u8>,
    /// `--margin` in dots; only sent with the reference profile (FR-PRN-05).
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
    /// More pages follow or `--chain`: end with `0C` instead of `1A` (FR-PRN-04, FR-OUT-03).
    pub continued: bool,
    /// The same for all pages of the job.
    pub settings: PageSettings,
}

impl PageSettings {
    /// `ESC i K` for high resolution (bit 6) and half cut (bit 2), plus bit 3 (no chain) without
    /// `--chain` (FR-PRN-07, FR-PRN-09; as the C version, Q-118 (5)); `None` without both.
    fn advanced_mode(self) -> Option<Command> {
        let mut mode = 0;
        if self.high_resolution {
            mode |= ADVANCED_HIGH_RESOLUTION;
        }
        if self.half_cut {
            mode |= ADVANCED_HALF_CUT;
        }
        (mode != 0).then(|| {
            let chain = if self.chain { 0 } else { ADVANCED_NO_CHAIN };
            Command::AdvancedMode(mode | chain)
        })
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
}

/// An open print job on one printer; see the module documentation.
pub struct Session<'a, O = NoObserver> {
    link: Link<'a, O>,
    device: DeviceInfo,
    profile: Profile,
}

impl<O> std::fmt::Debug for Session<'_, O> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("device", &self.device.name)
            .field("profile", &self.profile)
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
        (
            Self {
                link,
                device,
                profile: Profile::of(&device),
            },
            error,
        )
    }

    /// The device of this session.
    pub fn device(&self) -> &DeviceInfo {
        &self.device
    }

    /// The protocol profile of the device.
    pub fn profile(&self) -> Profile {
        self.profile
    }

    /// What was observed so far.
    pub fn observer(&mut self) -> &mut O {
        &mut self.link.observer
    }

    /// Requests the status and reads the reply (FR-USB-03, Ref. 4 "ESC i S").
    ///
    /// Polls every 100 ms; gives up after `timeout_s · 10` polls (never with `0`). Notifications
    /// and phase changes that arrive before the reply are passed to the observer and skipped.
    ///
    /// # Errors
    /// [`StatusReadError`].
    pub fn request_status(&mut self, timeout_s: u32) -> Result<Status, StatusReadError> {
        self.link
            .send(&Command::StatusRequest)
            .map_err(StatusReadError::Transport)?;
        let mut polls: u64 = 0;
        loop {
            let bytes = match self.link.read(STATUS_POLL) {
                Ok(bytes) => bytes,
                Err(TransportError::Timeout) => {
                    polls += 1;
                    if timeout_s != 0 && polls > u64::from(timeout_s) * 10 {
                        return Err(StatusReadError::Timeout(timeout_s));
                    }
                    continue;
                }
                Err(error) => return Err(StatusReadError::Transport(error)),
            };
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
    /// [`PrintError::ImageTooLarge`] before anything is sent; [`PrintError::Write`].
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
        let compress = settings.compress && self.profile.is_reference();
        for command in self.control_codes(page) {
            self.link.send(&command).map_err(PrintError::Write)?;
            if command == Command::RasterMode
                && self.profile == Profile::Flags
                && flags.contains(DeviceFlags::P700_INIT)
            {
                // P7 models answer raster mode with a status (C version); drop it.
                if let Ok(bytes) = self.link.read(P700_STATUS_FLUSH) {
                    self.link.observer.discarded(&bytes);
                }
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
        Ok(Printing { session: self })
    }

    fn control_codes(&self, page: &Page<'_>) -> Vec<Command> {
        let flags = self.device.flags;
        let (lines, settings) = (page.image.length(), page.settings);
        let mut commands = Vec::new();
        match self.profile {
            Profile::Reference { auto_status } => {
                // Ref. 2.1 (2): raster mode, notification, print information, various mode,
                // advanced mode, margin, compression. E17, E27, E18, E19, FR-PRN-07, FR-PRN-05.
                commands.push(Command::RasterMode);
                if auto_status {
                    commands.push(Command::AutoStatusNotification(true));
                }
                commands.push(Command::PrintInformation {
                    valid: PI_WIDTH | PI_RECOVER,
                    media_type: settings.media_type,
                    width_mm: settings.width_mm,
                    raster_lines: lines,
                    page: u8::from(!page.first),
                });
                if settings.auto_cut
                    || settings.cut_each.is_some()
                    || (settings.precut && flags.contains(DeviceFlags::HAS_PRECUT))
                {
                    commands.push(Command::VariousMode(MODE_AUTO_CUT));
                }
                commands.extend(settings.cut_each.map(Command::CutEach));
                commands.extend(settings.advanced_mode());
                if let Some(dots) = settings.margin_dots {
                    commands.push(Command::Margin(dots));
                }
                if settings.compress || flags.contains(DeviceFlags::RASTER_PACKBITS) {
                    commands.push(Command::Compression(Compression::Tiff));
                }
            }
            Profile::Flags => {
                // FR-PRN-02 steps 3–8 (C version).
                let magic = flags.contains(DeviceFlags::D460BT_MAGIC);
                if flags.contains(DeviceFlags::RASTER_PACKBITS) {
                    commands.push(Command::Compression(Compression::Tiff));
                }
                commands.push(if flags.contains(DeviceFlags::P700_INIT) {
                    Command::RasterMode
                } else {
                    Command::LegacyRasterStart
                });
                if flags.contains(DeviceFlags::USE_INFO_CMD) {
                    // Ref-P900, Ref-E5 4 "ESC i z": media type 09 for high resolution.
                    let laminated = settings.high_resolution
                        && flags.contains(DeviceFlags::HIGH_RESOLUTION_LAMINATED);
                    commands.push(Command::PrintInformation {
                        valid: 0,
                        media_type: if laminated {
                            MEDIA_TYPE_HIGH_RESOLUTION
                        } else {
                            0
                        },
                        width_mm: settings.width_mm,
                        raster_lines: lines,
                        page: if magic { 0x02 } else { 0x00 },
                    });
                }
                if magic {
                    commands.push(Command::D460btMagic);
                }
                // FR-OUT-05: ESC i A works with auto cut on (as C).
                if settings.cut_each.is_some()
                    || (settings.precut && flags.contains(DeviceFlags::HAS_PRECUT))
                {
                    commands.push(Command::VariousMode(MODE_AUTO_CUT));
                }
                commands.extend(settings.cut_each.map(Command::CutEach));
                // FR-PRN-02 step 8: `ESC i K` replaces the chain command (FR-PRN-07).
                if let Some(advanced) = settings.advanced_mode() {
                    commands.push(advanced);
                } else if magic && settings.chain {
                    commands.push(Command::D460btChain);
                }
            }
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
    /// [`COMPLETION_TIMEOUT`]; a missing phase change after "printing completed" is not an error.
    ///
    /// # Errors
    /// [`PrintError`] for an error status, "turned off", an invalid status or a timeout.
    pub fn wait_completed(self) -> Result<(), PrintError> {
        let link = &mut self.session.link;
        let mut completed = false;
        loop {
            let Some(bytes) = read_within(link, COMPLETION_TIMEOUT)? else {
                return if completed {
                    Ok(())
                } else {
                    Err(PrintError::Timeout)
                };
            };
            let status = Status::parse(&bytes).map_err(|_| PrintError::BadStatus(bytes.len()))?;
            link.observer.received(&status);
            match status.kind() {
                StatusKind::PrintingCompleted => completed = true,
                StatusKind::PhaseChange {
                    phase_type: phase_type::EDITING,
                    ..
                } if completed => {
                    return Ok(());
                }
                // A reply here can only be a late one (Q-58); skip it like notifications.
                StatusKind::Reply
                | StatusKind::Notification(_)
                | StatusKind::PhaseChange { .. } => {}
                StatusKind::Error(text) => return Err(PrintError::Printer(text)),
                StatusKind::TurnedOff => return Err(PrintError::TurnedOff),
                StatusKind::Invalid(value) => return Err(PrintError::InvalidStatusType(value)),
            }
        }
    }
}

/// Polls until a status arrives or `limit` has passed on the clock.
fn read_within<O: Observer>(
    link: &mut Link<'_, O>,
    limit: Duration,
) -> Result<Option<Vec<u8>>, PrintError> {
    let deadline = link.clock.now() + limit;
    loop {
        match link.read(STATUS_POLL) {
            Ok(bytes) => return Ok(Some(bytes)),
            Err(TransportError::Timeout) => {
                if link.clock.now() >= deadline {
                    return Ok(None);
                }
            }
            Err(error) => return Err(PrintError::Read(error)),
        }
    }
}
