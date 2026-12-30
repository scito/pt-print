// SPDX-License-Identifier: GPL-3.0-only
//! Use cases with a printer (FR-USB-01…03, FR-STS-01/02, FR-PRN, FR-CUT, FR-INF-01, FR-OUT-02/03).
//!
//! [`execute`] runs any [`LabelRequest`]: it finds and opens the printer, starts the session,
//! reads the status, and then shows the info, cuts, writes the PNG in the printer's tape width or
//! prints. Everything the user should see is passed to a [`Reporter`] as an [`Event`]; the CLI
//! decides about wording and streams.

use std::cell::RefCell;
use std::time::Duration;

use pt_print_protocol::device::{
    DeviceFlags, find_by_name, find_by_usb_id, model_of_bluetooth_name,
};
use pt_print_protocol::session::{Observer, Page, PrintError, Profile, Session, StatusReadError};
use pt_print_protocol::status::{MEDIA_TYPE_LAMINATED, error_bit};
use pt_print_protocol::{
    BluetoothConnector, Clock, DeviceDiscovery, DeviceInfo, PairedDevice, PairedState, RasterImage,
    SerialPortKind, Status, StatusKind, TapeInfo, Transport, TransportError, UsbDeviceInfo, raster,
    tape,
};
use pt_print_render::{
    Bitmap, Ends, Label, Length, LostLine, RenderEvent, Resolution, TapePreview, join,
};

use crate::OptionId;
use crate::lp::{self, Spooled};
use crate::output::{
    Across, Lengths, PngWritten, Ports, UseCaseError, images, render, show, with_columns,
    write_labels, write_png,
};
use crate::preview::{self, LabelLengths, LongLabel, MinimumLength, Pieces, Strips, Tape, Usage};
use crate::records::RecordPlace;
use crate::request::{
    AUTO_BT_CHANNELS, Action, BtAddress, BtChannel, DEFAULT_MODEL, LabelRequest, OutputTarget,
    PrinterTarget, Settings, WidthSource,
};

/// The printer side of the environment (NFR-14).
pub struct Devices<'a> {
    /// USB enumeration.
    pub discovery: &'a mut dyn DeviceDiscovery,
    /// Bluetooth RFCOMM connections (FR-BT-01).
    pub bluetooth: &'a mut dyn BluetoothConnector,
    /// Time source for polling and timeouts.
    pub clock: &'a dyn Clock,
}

impl std::fmt::Debug for Devices<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Devices").finish_non_exhaustive()
    }
}

/// Something the user should see, in the order it happens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// From rendering (font size, font file, font config warning).
    Render(RenderEvent),
    /// `<Name> found on USB bus <b>, device <d>, serial <s>` (FR-USB-01, FR-EXT-02).
    Found(ConnectedPrinter),
    /// `connecting to <MAC> on channel <n>` (FR-BT-01).
    Connecting {
        /// MAC address.
        address: String,
        /// RFCOMM channel.
        channel: u32,
    },
    /// `connecting to <port>` (FR-PLT-02).
    ConnectingPort(String),
    /// `found printer on channel <n>`: the channel search found the printer (FR-BT-03).
    FoundChannel(u32),
    /// `--model` other than PT-P710BT over Bluetooth (FR-BT-02).
    UntestedBluetoothModel(&'static str),
    /// Invalidate + initialize could not be sent (FR-USB-02); the job goes on.
    InitFailed(TransportError),
    /// The tape width of the status is not in the tape table (FR-USB-03); width 0 px.
    UnknownTapeWidth(u8),
    /// The printer's resolution is neither 180 nor 360 dpi (FR-USB-03); width 0 px.
    UnsupportedDpi(u16),
    /// `--margin` given for a model without reference (FR-PRN-05).
    MarginIgnored(&'static str),
    /// `--compress` given for a model without reference (FR-PRN-08).
    CompressIgnored(&'static str),
    /// `--halfcut` given for a model without half cutter (FR-PRN-09).
    HalfCutIgnored(&'static str),
    /// `--full-width` given for a model without a Brother reference (FR-OUT-08).
    FullWidthIgnored(&'static str),
    /// `--full-width` with a tape whose width in dots is not known, or heat shrink tube
    /// (FR-OUT-08).
    FullWidthUnknownTape,
    /// `--compensate-cut` given for a model not known to lose a raster line (FR-PRN-10).
    CompensateCutIgnored(&'static str),
    /// `--high-resolution` given for a model without high resolution (FR-PRN-07).
    HighResolutionIgnored(&'static str),
    /// `--high-resolution` on a model that prints it on laminated tape only, with other tape
    /// (FR-PRN-07).
    HighResolutionNeedsLaminated(&'static str),
    /// The length of each label and the note on the minimum length before printing, as with the
    /// preview (Q-98); not with `--preview`, which shows them already.
    LabelLengths(LabelLengths),
    /// `-w`, `-L` without `--preview`: a label longer than a printer prints (FR-PRN-06).
    LongerThanMaximum(LongLabel),
    /// `image size (Wpx x Hpx)` before each page (FR-PRN-02).
    ImageSize {
        /// Label length.
        length: u32,
        /// Image height.
        height: u32,
    },
    /// `--debug`: head width and offset of the image (E4).
    Offset {
        /// Pins of the head.
        max_px: u16,
        /// Bit position of the lowest pixel.
        offset: i64,
    },
    /// `--debug`: an annotated command line or status (NFR-14 decoder).
    Wire(String),
    /// `-v`: a label of a series or a copy is printed, or sent where the program does not wait
    /// for the printer (FR-EXT-19).
    LabelDone {
        /// Which label.
        label: DoneLabel,
        /// Whether the printer reported it printed; otherwise it was sent.
        printed: bool,
    },
}

/// The label of [`Event::LabelDone`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DoneLabel {
    /// A record of `--sequence` or `--data`, with the copy if there are several.
    Record(RecordPlace),
    /// Copies of a label that is no series: one, or those of a strip printed as one page
    /// (Q-243).
    Copies {
        /// Number of the first copy, from 1.
        first: u32,
        /// Number of the last copy.
        last: u32,
        /// How many there are.
        of: u32,
    },
}

/// Receives [`Event`]s.
pub trait Reporter {
    /// One event.
    fn report(&mut self, event: Event);
}

impl Reporter for Vec<Event> {
    fn report(&mut self, event: Event) {
        self.push(event);
    }
}

/// Result of `--info` (FR-INF-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoReport {
    /// Resolution of the printer.
    pub dpi: u16,
    /// Pins of the print head.
    pub max_px: u16,
    /// Printable pixels of the inserted tape.
    pub tape_px: u32,
    /// Shortest label without blank tape after it, for models with a minimum tape length in
    /// the device table (Q-97, Q-103).
    pub minimum: Option<MinimumLength>,
    /// The status reply.
    pub status: Status,
}

/// Margin in dots without a margin command: the printer default, the minimum of the Brother
/// references (14 dots: 2 mm at 180 dpi, 1 mm at 360 dpi; FR-PRN-05, device test, Q-103).
const DEFAULT_MARGIN_DOTS: u32 = 14;

/// Where the `LC` models lose a raster line with auto cut, in dots after the cut, and how many
/// lines to send twice for it: at the printer dpi and with high resolution (measured on the
/// PT-P710BT, 180 dpi; FR-PRN-10, Q-150, device tests Z1-Z12).
const LOST_LINE: (u32, u32) = (161, 1);
const LOST_LINES_HIGH_RESOLUTION: (u32, u32) = (320, 2);

/// Margin in dots sent by the `DM` models (`ESC i d 01 00`, E28).
const DM_MARGIN_DOTS: u32 = 1;

/// The shortest label that needs no blank tape after it: the minimum tape length of the device
/// minus both margins (Q-97, Q-103). `None` without a minimum tape length in the device table or
/// if the margins alone are longer. The margin is `--margin` (reference models only, FR-PRN-05),
/// 1 dot for `DM` models (E28), otherwise the printer default. Everything counts in dots at
/// `dpi` along the tape, also the default margin in high resolution (FR-PRN-07).
pub(crate) fn minimum_label(
    device: &DeviceInfo,
    profile: Profile,
    margin: Option<Ends>,
    dpi: u32,
) -> Option<MinimumLength> {
    let tape_cmm = u32::from(device.min_tape_cmm?);
    // the printer margin; a larger end is part of the image (Q-142)
    let margin = match margin {
        Some(margin) if profile.is_reference() => printer_margin(margin, dpi),
        _ => default_margin(device),
    };
    Length::CentiMm(tape_cmm)
        .to_px(dpi)
        .checked_sub(2 * margin)
        .filter(|px| *px > 0)
        .map(|px| MinimumLength { px, tape_cmm })
}

/// A model of `--list-supported -v` (FR-INF-02, FR-EXT-19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrinterModel {
    /// Name, e.g. `PT-P710BT`.
    pub name: &'static str,
    /// USB vendor ID, always Brother (`04f9`).
    pub vendor_id: u16,
    /// USB product ID.
    pub product_id: u16,
    /// Resolution in dpi.
    pub dpi: u16,
    /// Width of the print head in pixels.
    pub print_head_px: u16,
    /// The shortest label without blank tape after it, with the default margins (FR-INF-01).
    pub minimum: Option<MinimumLength>,
    /// The options that only some models support, those of this one (FR-PRN-05, FR-PRN-07 to
    /// FR-PRN-10, FR-PRN-03); empty for an unsupported model.
    pub options: Vec<OptionId>,
    /// `--high-resolution` only on laminated tape (`HL`, FR-PRN-07).
    pub high_resolution_laminated: bool,
    /// Whether the model can print at all: not with another raster transfer (`UR`).
    pub supported: bool,
}

/// The models of `--list-supported -v` in the order of the device table, without P-Lite entries
/// (FR-INF-02, FR-EXT-19).
pub fn supported_models() -> Vec<PrinterModel> {
    pt_print_protocol::device::DEVICES
        .iter()
        .filter(|device| !device.flags.contains(DeviceFlags::PLITE))
        .map(|device| {
            let profile = Profile::of(device);
            let supported = device.is_supported();
            let options = [
                (
                    OptionId::AutoCut,
                    device.flags.contains(DeviceFlags::HAS_PRECUT),
                ),
                (
                    OptionId::Halfcut,
                    device.flags.contains(DeviceFlags::HALF_CUT),
                ),
                (
                    OptionId::HighResolution,
                    device.flags.contains(DeviceFlags::HIGH_RESOLUTION),
                ),
                (OptionId::Compress, profile.is_reference()),
                (
                    OptionId::CompensateCut,
                    device.flags.contains(DeviceFlags::LOSES_LINE_AT_CUT),
                ),
                (OptionId::Margin, profile.is_reference()),
            ];
            PrinterModel {
                name: device.name,
                vendor_id: pt_print_protocol::device::BROTHER_VENDOR_ID,
                product_id: device.product_id,
                dpi: device.dpi,
                print_head_px: device.max_px,
                minimum: minimum_label(device, profile, None, u32::from(device.dpi)),
                options: options
                    .into_iter()
                    .filter(|(_, has)| supported && *has)
                    .map(|(option, _)| option)
                    .collect(),
                high_resolution_laminated: device
                    .flags
                    .contains(DeviceFlags::HIGH_RESOLUTION_LAMINATED),
                supported,
            }
        })
        .collect()
}

/// What [`execute`] did.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// `--info`.
    Info(InfoReport),
    /// `--cut`.
    Cut,
    /// The preview without output was closed (FR-PRV-01, Q-190).
    Shown,
    /// `-w`: the files written, one per section (FR-CUT); empty if there was nothing to render.
    Png(Vec<PngWritten>),
    /// Printed `copies` copies, or nothing if there was nothing to render.
    Printed {
        /// Pages sent (0 = nothing to render).
        pages: u32,
    },
    /// Handed to `lp` (FR-LP-01); `None` if there was nothing to render.
    Spooled(Option<Spooled>),
}

/// Errors with a printer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PrinterError {
    /// FR-USB-01, exit 5.
    #[error("No P-Touch printer found on USB (remember to put switch to position E)")]
    NotFound,
    /// `--usb-serial` matched no printer (FR-EXT-02), exit 5.
    #[error("No P-Touch printer with serial {0} found")]
    SerialNotFound(String),
    /// FR-USB-01, exit 5.
    #[error(
        "Printer is in P-Lite Mode, which is unsupported\n\nTurn off P-Lite mode by changing switch from position EL to position E\nor by pressing the PLite button for ~ 2 seconds (or consult the manual)"
    )]
    PLite,
    /// FR-USB-01, exit 5.
    #[error(
        "Unfortunately, that printer currently is unsupported (it has a different raster data transfer)"
    )]
    UnsupportedRaster,
    /// Enumerating USB devices failed, exit 5.
    #[error("cannot list USB devices: {0}")]
    Enumerate(TransportError),
    /// `--list-bluetooth`: no paired printer (FR-EXT-14), exit 5.
    #[error("No paired P-Touch printer found")]
    NoPairedPrinter,
    /// `-B auto` with several paired printers (FR-EXT-16), exit 5; the CLI lists them.
    #[error("several paired P-Touch printers found, choose one with -B <MAC>")]
    SeveralPairedPrinters(Vec<PairedDevice>),
    /// The paired devices cannot be listed (FR-EXT-14), exit 5.
    #[error("cannot list Bluetooth devices: {0}")]
    ListPaired(TransportError),
    /// Opening or claiming the device failed, exit 5 (Q-57).
    #[error("cannot open {name}: {error}")]
    Open {
        /// Model name.
        name: &'static str,
        /// Reason.
        error: TransportError,
    },
    /// FR-BT-01, exit 5.
    #[error("could not connect to bluetooth device {address} on channel {channel}: {error}")]
    Connect {
        /// MAC address.
        address: String,
        /// RFCOMM channel.
        channel: u32,
        /// Reason.
        error: TransportError,
    },
    /// FR-PLT-02, exit 5.
    #[error("could not open bluetooth port {port}: {error}")]
    OpenPort {
        /// Serial port.
        port: String,
        /// Reason.
        error: TransportError,
    },
    /// FR-USB-03, exit 1 (the CLI adds `ptouch_getstatus() failed`).
    #[error(transparent)]
    Status(StatusReadError),
    /// No status reply over Bluetooth (FR-BT-01), exit 1; the CLI adds `ptouch_getstatus()
    /// failed` and a hint on the channel.
    #[error("{error}")]
    BluetoothNoStatus {
        /// The timeout.
        error: StatusReadError,
        /// RFCOMM channel used.
        channel: u32,
    },
    /// `-N auto`: no channel of 1–30 answered (FR-BT-03, Q-82), exit 1.
    #[error(
        "no status reply on any bluetooth channel (1-30): the printer may be busy or another \
         program is connected to it"
    )]
    NoChannel,
    /// No status reply over a Bluetooth serial port (FR-PLT-02), exit 1; the CLI adds
    /// `ptouch_getstatus() failed` and a hint.
    #[error("{error}")]
    BluetoothPortNoStatus {
        /// The timeout.
        error: StatusReadError,
        /// Serial port used.
        port: String,
    },
    /// Status type `02` or error bits before printing (FR-STS-01, Ref. 1 (3)), exit 1.
    #[error("{0}")]
    NotReady(String),
    /// `--require-tape`: another tape is in the printer (FR-EXT-10), exit 1; nothing was printed.
    #[error("wrong tape: {}", wrong_tape(*.inserted_mm, *.heat_shrink, .required))]
    WrongTape {
        /// Media width of the status.
        inserted_mm: u8,
        /// Heat shrink tube instead of tape.
        heat_shrink: bool,
        /// Width of `--require-tape` in mm.
        required: &'static str,
    },
    /// Status type `04` (FR-STS-01), exit 2.
    #[error("printer turned off")]
    TurnedOff,
    /// Unknown status type (FR-STS-01), exit 2.
    #[error("invalid status type 0x{0:02x}")]
    InvalidStatusType(u8),
    /// The label is higher than the tape (FR-PRN-02 step 1, E5), exit 1.
    #[error("{0}")]
    TooLarge(PrintError),
    /// The label is longer than the printer prints (FR-PRN-06), exit 1; nothing was sent.
    #[error("{0}")]
    TooLong(LongLabel),
    /// Sending or printing failed (FR-OUT-03, FR-STS-02), exit 2.
    #[error("{0}")]
    Print(PrintError),
    /// `--cut` failed (FR-CUT), exit 2; the CLI adds `cut failed`.
    #[error("{0}")]
    Cut(PrintError),
}

/// Runs a request (FR-OUT-02/03, FR-CUT, FR-INF-01).
///
/// # Errors
/// [`UseCaseError`] for render, PNG and printer errors.
pub fn execute(
    request: &LabelRequest,
    ports: &mut Ports<'_>,
    devices: &mut Devices<'_>,
    reporter: &mut dyn Reporter,
) -> Result<Outcome, UseCaseError> {
    let target = match &request.action {
        Action::WritePng {
            width: WidthSource::Printer(target),
            ..
        }
        | Action::Cut(target)
        | Action::Info(target)
        | Action::Print(OutputTarget::Printer(target)) => target,
        Action::WritePng { .. } => {
            preview::check_question(&request.settings, ports)?;
            return write_png(request, ports, reporter).map(Outcome::Png);
        }
        Action::Preview(width) => {
            // no question, so no terminal needed (Q-238)
            ports.preview.check().map_err(UseCaseError::from)?;
            if let WidthSource::Tape { tape, model } = width {
                show_inserted(request, model, tape, ports, reporter)?;
            } else {
                show(request, width, ports, reporter)?;
            }
            return Ok(Outcome::Shown);
        }
        Action::Print(OutputTarget::Lp(lp)) => {
            preview::check_question(&request.settings, ports)?;
            return lp::print(request, lp, ports, reporter).map(Outcome::Spooled);
        }
    };
    // FR-PRV-01: before any output, so before the printer is opened.
    if matches!(request.action, Action::WritePng { .. } | Action::Print(_)) {
        preview::check_question(&request.settings, ports)?;
    }
    let debug = RefCell::new(Vec::new());
    // `channel`: the RFCOMM channel used, also when found by `-N auto` (FR-BT-03).
    let (device, mut transport, channel) = match target {
        PrinterTarget::Usb => {
            let serial = request.settings.usb_serial.as_deref();
            let (device, transport) = open_usb(devices.discovery, serial, reporter)?;
            (device, transport, None)
        }
        PrinterTarget::Bluetooth {
            address,
            channel,
            model,
        } => {
            let printer = bluetooth_printer(devices.bluetooth, address, *model)?;
            let settings = &request.settings;
            let (device, transport, channel) =
                open_rfcomm(devices, printer, *channel, settings, &debug, reporter)?;
            (device, transport, Some(channel))
        }
        PrinterTarget::BluetoothPort { port, model } => {
            let (device, transport) =
                open_bluetooth_port(devices.bluetooth, port, model, reporter)?;
            (device, transport, None)
        }
    };
    let bluetooth = !matches!(target, PrinterTarget::Usb);
    let mut observer = DebugSink {
        lines: &debug,
        enabled: request.settings.debug,
    };
    let (mut session, init_error) =
        Session::start(transport.as_mut(), devices.clock, &mut observer, device);
    if let Some(error) = init_error {
        reporter.report(Event::InitFailed(error));
    }
    let mut result = run_session(request, &mut session, ports, reporter, &debug, bluetooth);
    // A serial port that accepts no data fails when the request is sent (Q-164).
    let serial_port = matches!(target, PrinterTarget::BluetoothPort { .. });
    if let Err(UseCaseError::Printer(PrinterError::Status(error))) = &result
        && (matches!(error, StatusReadError::Timeout(_))
            || (serial_port && *error == StatusReadError::Transport(TransportError::Timeout)))
    {
        // A wrong channel or a second connection both end here (device tests B1, B7, B10).
        let error = error.clone();
        match (target, channel) {
            (PrinterTarget::Bluetooth { .. }, Some(channel)) => {
                result = Err(PrinterError::BluetoothNoStatus { error, channel }.into());
            }
            (PrinterTarget::BluetoothPort { port, .. }, _) => {
                result = Err(PrinterError::BluetoothPortNoStatus {
                    error,
                    port: port.clone(),
                }
                .into());
            }
            _ => {}
        }
    }
    let _ = session.close();
    flush(reporter, &debug);
    result
}

/// The status before the job (FR-USB-03); an error, a turned off printer or an invalid status
/// type ends the job. `--info` shows the error bits instead, and `-w` goes on if the tape width is
/// known (Q-151).
fn printer_status(
    session: &mut Session<'_>,
    request: &LabelRequest,
    reporter: &mut dyn Reporter,
    debug: &RefCell<Vec<String>>,
) -> Result<Status, PrinterError> {
    let timeout = request.settings.status_timeout(session.device());
    let status = session
        .request_status(timeout)
        .map_err(PrinterError::Status);
    flush(reporter, debug);
    let status = status?;
    let tolerated = status.errors() != 0
        && match request.action {
            Action::Info(_) => true,
            Action::WritePng { .. } => tape::find_by_mm(status.media_width_mm()).is_some(),
            _ => false,
        };
    match status.kind() {
        StatusKind::Error(_) if tolerated => Ok(status),
        StatusKind::Error(text) => Err(PrinterError::NotReady(text)),
        StatusKind::TurnedOff => Err(PrinterError::TurnedOff),
        StatusKind::Invalid(value) => Err(PrinterError::InvalidStatusType(value)),
        _ => Ok(status),
    }
}

fn wrong_tape(inserted_mm: u8, heat_shrink: bool, required: &str) -> String {
    if heat_shrink {
        return format!("heat shrink tube in the printer, {required} mm tape required");
    }
    let inserted = tape::find_by_mm(inserted_mm).map_or_else(
        || inserted_mm.to_string(),
        |tape| tape.width_mm().to_owned(),
    );
    format!("{inserted} mm in the printer, {required} mm required")
}

/// `--require-tape` (FR-EXT-10): the width of the tape in the printer; heat shrink tube is no tape.
fn check_tape(request: &LabelRequest, status: &Status) -> Result<(), PrinterError> {
    let Some(required) = request.settings.require_tape else {
        return Ok(());
    };
    let heat_shrink = tape::is_heat_shrink(status.media_type());
    if status.media_width_mm() == required.status_mm && !heat_shrink {
        return Ok(());
    }
    Err(PrinterError::WrongTape {
        inserted_mm: status.media_width_mm(),
        heat_shrink,
        required: required.width_mm(),
    })
}

/// `--margin` for the printer; with `-w` it is a part of the image instead (Q-191 (4)).
fn printer_margins(request: &LabelRequest) -> Option<Ends> {
    match request.action {
        Action::WritePng { .. } => None,
        _ => request.settings.margin,
    }
}

/// The lengths of labels on the inserted tape.
fn lengths_at(
    request: &LabelRequest,
    device: &DeviceInfo,
    status: &Status,
    resolution: Resolution,
) -> Lengths {
    let profile = Profile::of(device);
    let minimum = minimum_label(device, profile, printer_margins(request), resolution.along);
    Lengths::new(resolution, minimum, Some(status.media_type()))
}

fn run_session(
    request: &LabelRequest,
    session: &mut Session<'_>,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
    debug: &RefCell<Vec<String>>,
    bluetooth: bool,
) -> Result<Outcome, UseCaseError> {
    let settings = &request.settings;
    let status = printer_status(session, request, reporter, debug)?;
    let device = *session.device();
    let tape_px = tape_width_px(&device, &status, reporter);
    match &request.action {
        Action::Info(_) => {
            return Ok(Outcome::Info(InfoReport {
                dpi: device.dpi,
                max_px: device.max_px,
                tape_px,
                minimum: lengths_at(
                    request,
                    &device,
                    &status,
                    Resolution::square(u32::from(device.dpi)),
                )
                .minimum,
                status,
            }));
        }
        Action::WritePng { path, .. } => {
            check_tape(request, &status)?;
            let resolution = resolution(settings, &device, status.media_type(), reporter);
            let lengths = lengths_at(request, &device, &status, resolution);
            let across = across(settings, &device, Media::of(&status), tape_px, reporter);
            let shown = Shown {
                device: &device,
                media: Media::of(&status),
                across,
                resolution,
            };
            let tape = shown.tape();
            let written = write_labels(request, path, across, lengths, &tape, ports, reporter)?;
            return Ok(Outcome::Png(written));
        }
        _ => {}
    }
    // Ref. 1 (3): print only if no error is reported (Q-56).
    if let Some(text) = pt_print_protocol::status::error_text(status.errors()) {
        return Err(PrinterError::NotReady(text).into());
    }
    let pages = PageInput {
        tape_px,
        media_type: status.media_type(),
        width_mm: status.media_width_mm(),
        high_resolution: false,
        compress: false,
        half_cut: false,
        compensate_cut: false,
    };
    if let Action::Cut(_) = request.action {
        // Bluetooth always waits for the end of printing (FR-STS-02).
        let wait = session.profile().is_reference() || bluetooth;
        cut(session, &pages, settings, reporter, debug, wait)?;
        return Ok(Outcome::Cut);
    }
    check_tape(request, &status)?;
    let printer = Printer {
        device,
        status,
        bluetooth,
    };
    print(request, session, &printer, pages, ports, reporter, debug)
}

/// The printer of a print job.
struct Printer {
    device: DeviceInfo,
    status: Status,
    bluetooth: bool,
}

/// Renders the labels, shows the preview and prints them (FR-PRN, FR-OUT-03, FR-PRV-01).
fn print(
    request: &LabelRequest,
    session: &mut Session<'_>,
    printer: &Printer,
    mut pages: PageInput,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
    debug: &RefCell<Vec<String>>,
) -> Result<Outcome, UseCaseError> {
    let settings = &request.settings;
    let Printer {
        device,
        status,
        bluetooth,
    } = printer;
    let profile = session.profile();
    let reference = profile.is_reference();
    let tape_px = pages.tape_px;
    let resolution = resolution(settings, device, status.media_type(), reporter);
    pages.high_resolution = resolution.stretch() > 1;
    pages.switches(settings, device, profile, reporter);
    let mut lengths = lengths_at(request, device, status, resolution);
    let across = across(settings, device, Media::of(status), tape_px, reporter);
    pages.tape_px = across.print_width + 2 * across.overlap;
    let mut events = Vec::new();
    let labels = render(request, across, resolution, ports, &mut events);
    forward(reporter, events);
    let rendered = labels?;
    let labels = with_margin_lines(
        images(&rendered.labels),
        settings.margin,
        profile,
        resolution.along,
    );
    if labels.is_empty() {
        return Ok(Outcome::Printed { pages: 0 });
    }
    let maximum = lengths.maximum.dots;
    // FR-PRN-06: before the preview and before anything is sent.
    if let Some(label) = lengths.of(request, &labels).too_long().next() {
        let index = label.number.map_or(0, |number| number - 1);
        return Err(rendered.located(request, index, None, PrinterError::TooLong(label)));
    }
    let margin = margin_dots(settings.margin, device, profile, resolution, reporter);
    let cutting = Cutting::new(request, device, &labels, margin, maximum);
    lengths.strips = cutting.copies.several().then_some(cutting.copies);
    let shown = Shown {
        device,
        media: Media::of(status),
        across,
        resolution,
    };
    preview::confirm(
        settings,
        || shown.image(request, &rendered.labels, &cutting),
        &lengths.of(request, &labels),
        ports,
    )?;
    let Cutting {
        job,
        cut_each,
        precut,
        cut_first,
        ..
    } = cutting;
    let job = pages.compensated(job, precut, margin, maximum);
    if !settings.preview {
        reporter.report(Event::LabelLengths(lengths.of(request, &labels)));
    }
    if cut_first {
        // FR-OUT-05, Q-123 (2): a cut of its own as the standalone -C, then the strips.
        cut(
            session,
            &pages,
            settings,
            reporter,
            debug,
            reference || *bluetooth,
        )?;
    }
    let plan = Plan {
        pages: &pages,
        job: &job,
        margin,
        cut_each,
        precut,
        new_job: reference && cut_first,
        // -C after the last section cuts even with --chain (Q-92).
        chain: settings.chain && !request.cut_after,
        reference,
        bluetooth: *bluetooth,
    };
    let located = |section: u32, copy, error: PrinterError| {
        rendered.located(request, section as usize, copy, error)
    };
    let place = |section: u32| rendered.place(request, section as usize);
    let progress: Option<&dyn Fn(u32) -> Option<RecordPlace>> = settings.verbose.then_some(&place);
    print_pages(
        session,
        &plan,
        reporter,
        (debug, settings.debug),
        &located,
        progress,
    )
}

/// Where the tape is cut (FR-OUT-05, FR-CUT).
struct Cutting {
    /// The copies and strips as given.
    copies: Strips,
    job: JobPages,
    /// Models with `ESC i A` cut between copies with it.
    cut_each: Option<u8>,
    /// Auto cut in the first page.
    precut: bool,
    /// A cut of its own before the first page.
    cut_first: bool,
}

impl Cutting {
    fn new(
        request: &LabelRequest,
        device: &DeviceInfo,
        labels: &[Bitmap],
        margin: Option<u16>,
        maximum: u32,
    ) -> Self {
        let settings = &request.settings;
        let reference = Profile::of(device).is_reference();
        let sections = u32::try_from(labels.len()).unwrap_or(u32::MAX);
        let strips = Strips::new(settings.copies, settings.cut_every, sections);
        let job = JobPages::new(labels, strips, reference, margin, maximum);
        let cut_each = (!reference
            && device.flags.contains(DeviceFlags::CUT_EACH)
            && strips.size < strips.copies)
            .then(|| u8::try_from(strips.size).unwrap_or(u8::MAX));
        let (precut, cut_first) = precut(settings, request, device, job.strips, cut_each);
        Self {
            copies: strips,
            job,
            cut_each,
            precut,
            cut_first,
        }
    }

    /// Jobs that start with the blank tape between cutter and print head: strips printed as jobs
    /// of their own and the cut before them have it each (FR-OUT-05, Q-149).
    fn jobs(&self) -> u32 {
        let (full, rest) = self.job.strips.counts();
        let strips = if self.job.strips.several() {
            full + u32::from(rest > 0)
        } else {
            1
        };
        strips + u32::from(self.cut_first)
    }

    /// Whether the first page of `device` has auto cut, which cuts off the blank tape between
    /// cutter and print head (E19).
    fn cuts_at_the_start(&self, device: &DeviceInfo) -> bool {
        self.job.auto_cut()
            || self.cut_each.is_some()
            || (self.precut && device.flags.contains(DeviceFlags::HAS_PRECUT))
    }
}

/// What the preview needs to know about the printer (FR-PRV-01).
struct Shown<'a> {
    device: &'a DeviceInfo,
    media: Media,
    across: Across,
    resolution: Resolution,
}

impl Shown<'_> {
    /// The preview of `labels` as this printer prints and cuts them.
    fn image(&self, request: &LabelRequest, labels: &[Label], cutting: &Cutting) -> TapePreview {
        let labels: Vec<Label> = labels
            .iter()
            .map(|label| Label {
                image: label.image.without_overlap(self.across.overlap),
                margins: label.margins.clone(),
                contents: label.contents.clone(),
                font_sizes: label.font_sizes.clone(),
            })
            .collect();
        let along = self.resolution.along;
        let auto_cut = cutting.cuts_at_the_start(self.device);
        let dots =
            |cmm: Option<u16>| cmm.map_or(0, |cmm| Length::CentiMm(u32::from(cmm)).to_px(along));
        let settings = &request.settings;
        let blank = dots(self.device.blank_start_cmm);
        let loses_line = auto_cut && self.device.flags.contains(DeviceFlags::LOSES_LINE_AT_CUT);
        let (at, count) = if self.resolution.stretch() > 1 {
            LOST_LINES_HIGH_RESOLUTION
        } else {
            LOST_LINE
        };
        let pieces = Pieces {
            margins: Some(margins(self.device, settings.margin, along)),
            blank_start: if auto_cut { 0 } else { blank },
            minimum: dots(self.device.min_tape_cmm),
            copies: cutting.copies.size,
            auto_cut: Some(auto_cut),
            open_end: settings.chain && !request.cut_after,
            usage: Some(Usage {
                strips: cutting.copies,
                blank,
                blanks: cutting.jobs(),
            }),
            lost: loses_line.then_some(LostLine { at, count }),
            compensated: settings.compensate_cut,
            shown: preview::labels_shown(request),
        };
        preview::image(&labels, &self.tape(), pieces, self.resolution)
    }

    fn tape(&self) -> Tape {
        let heat_shrink = tape::is_heat_shrink(self.media.media_type);
        Tape {
            model: Some(self.device.name),
            colors: self
                .media
                .colors
                .and_then(|(text, tape)| preview::colors(text, tape)),
            ..Tape::new(self.media.tape, heat_shrink, self.across.edge)
        }
    }
}

/// The preview without output for `--tape-width` (FR-PRV-01, Q-190): the labels as `device` would
/// print them.
fn show_inserted(
    request: &LabelRequest,
    device: &DeviceInfo,
    tape: &'static TapeInfo,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<(), UseCaseError> {
    let settings = &request.settings;
    let profile = Profile::of(device);
    let (across, mut lengths, _) = inserted_tape(settings, device, tape, reporter);
    let resolution = lengths.resolution;
    let mut events = Vec::new();
    let labels = render(request, across, resolution, ports, &mut events);
    forward(reporter, events);
    let rendered = labels?.labels;
    if rendered.is_empty() {
        return Ok(());
    }
    let margin = margin_dots(settings.margin, device, profile, resolution, reporter);
    let labels = with_margin_lines(
        images(&rendered),
        settings.margin,
        profile,
        resolution.along,
    );
    let cutting = Cutting::new(request, device, &labels, margin, lengths.maximum.dots);
    lengths.strips = cutting.copies.several().then_some(cutting.copies);
    lengths.minimum = minimum_label(device, profile, settings.margin, resolution.along);
    let shown = Shown {
        device,
        media: Media::inserted(tape),
        across,
        resolution,
    };
    let image = shown.image(request, &rendered, &cutting);
    preview::show(&image, &lengths.of(request, &labels), ports)
}

/// The margins before and after a label in dots along the tape: `--margin` on reference models,
/// otherwise the ones the printer keeps by itself.
fn margins(device: &DeviceInfo, margin: Option<Ends>, dpi: u32) -> (u32, u32) {
    match margin {
        Some(margin) if Profile::of(device).is_reference() => margin.to_px(dpi),
        _ => (default_margin(device), default_margin(device)),
    }
}

/// The margin in dots without a margin command (Q-103, E28).
fn default_margin(device: &DeviceInfo) -> u32 {
    if device.flags.contains(DeviceFlags::D460BT_MAGIC) {
        DM_MARGIN_DOTS
    } else {
        DEFAULT_MARGIN_DOTS
    }
}

/// The images of a job and how often they are printed (FR-OUT-03, FR-OUT-05).
struct JobPages {
    images: Vec<RasterImage>,
    /// Index into `images` for every page of one copy.
    order: Vec<usize>,
    copies: u32,
    strips: Strips,
    /// The strips if every page is one of them (Q-149).
    joined: Option<Strips>,
}

impl JobPages {
    /// One page per section and copy; on reference models a strip of several copies is one page
    /// like a section of `-C` (Q-149), unless it would be longer than `maximum` (FR-PRN-06).
    /// `margin` is the one sent with `ESC i d`.
    fn new(
        labels: &[Bitmap],
        strips: Strips,
        reference: bool,
        margin: Option<u16>,
        maximum: u32,
    ) -> Self {
        if let [label] = labels
            && reference
            && strips.several()
        {
            let gap = 2 * margin.map_or(DEFAULT_MARGIN_DOTS, u32::from);
            if let Some(joined) = Self::joined(label, strips, gap, maximum) {
                return joined;
            }
        }
        Self {
            images: labels.iter().map(raster_image).collect(),
            order: (0..labels.len()).collect(),
            copies: strips.copies,
            strips,
            joined: None,
        }
    }

    /// Every strip as one image, with `gap` white raster lines between its copies.
    fn joined(label: &Bitmap, strips: Strips, gap: u32, maximum: u32) -> Option<Self> {
        let length = u64::from(label.width()) * u64::from(strips.size)
            + u64::from(gap) * u64::from(strips.size - 1);
        if length > u64::from(maximum) {
            return None;
        }
        let strip = |copies: u32| {
            let mut parts = vec![label.clone()];
            for _ in 1..copies {
                parts.push(Bitmap::new(gap, label.height()));
                parts.push(label.clone());
            }
            join(&parts).as_ref().map(raster_image)
        };
        let (full, rest) = strips.counts();
        let mut images = vec![strip(strips.size)?];
        let mut order = vec![0; usize::try_from(full).ok()?];
        if rest > 0 {
            images.push(strip(rest)?);
            order.push(1);
        }
        Some(Self {
            images,
            order,
            copies: 1,
            strips: Strips::new(1, 1, 1),
            joined: Some(strips),
        })
    }
}

impl JobPages {
    /// Number of pages of the job.
    fn total(&self) -> u32 {
        self.copies
            .saturating_mul(u32::try_from(self.order.len()).unwrap_or(u32::MAX))
    }

    /// Auto cut in every page (Q-60, Q-92), also without `--auto-cut`.
    fn auto_cut(&self) -> bool {
        self.total() > 1 && !self.strips.several()
    }
}

/// What the page loop needs (FR-OUT-03, FR-OUT-05).
#[allow(clippy::struct_excessive_bools)] // independent switches of the request and transport
struct Plan<'p> {
    pages: &'p PageInput,
    job: &'p JobPages,
    margin: Option<u16>,
    cut_each: Option<u8>,
    precut: bool,
    /// The first page starts a new job (after the cut of `cut_first`, reference models).
    new_job: bool,
    chain: bool,
    reference: bool,
    bluetooth: bool,
}

/// Sends every copy of every section (FR-OUT-03), cut as `-C` and `--cut-every` say (FR-CUT,
/// FR-OUT-05). `located` adds the record to an error, from its section and copy (FR-EXT-08).
fn print_pages(
    session: &mut Session<'_>,
    plan: &Plan<'_>,
    reporter: &mut dyn Reporter,
    (debug, debug_on): (&RefCell<Vec<String>>, bool),
    located: &dyn Fn(u32, Option<(u32, u32)>, PrinterError) -> UseCaseError,
    progress: Option<&dyn Fn(u32) -> Option<RecordPlace>>,
) -> Result<Outcome, UseCaseError> {
    let Plan {
        pages,
        job,
        margin,
        cut_each,
        precut,
        new_job,
        chain,
        reference,
        bluetooth,
    } = *plan;
    let strips = job.strips;
    let sections = u32::try_from(job.order.len()).unwrap_or(u32::MAX);
    let total = job.total();
    let mut new_job = new_job;
    for (index, &page) in (0..total).zip(job.order.iter().cycle()) {
        let image = &job.images[page];
        let last = index + 1 == total;
        let (copy, section) = (index / sections, index % sections);
        // -C cuts between sections, --cut-every between copies (FR-CUT, FR-OUT-05).
        let cut_after = !last && (section + 1 < sections || strips.ends_strip(copy));
        let continued = if last {
            chain
        } else if reference {
            // Strips of one copy: auto cut in every page (Q-60, Q-92); longer strips: one job
            // per strip, ended with 1A (Q-121 (a)).
            !strips.several() || !cut_after
        } else {
            // ESC i A cuts by itself; otherwise 1A ends a strip (FR-CUT).
            cut_each.is_some() || !cut_after
        };
        let several = (job.copies > 1).then_some((copy + 1, job.copies));
        let located = |error| located(section, several, error);
        if new_job {
            let next = session.next_job().map_err(PrinterError::Print);
            next.map_err(located)?;
        }
        let page = Page {
            first: index == 0 || new_job,
            auto_cut: job.auto_cut(),
            cut_each,
            ..pages.page(image, index, continued, chain, precut, margin)
        };
        // Reference models wait after every page, with --chain after the last one too (E22,
        // Q-118); over Bluetooth the others wait after the last one, except with --chain
        // (FR-STS-02).
        let wait = reference || (bluetooth && last && !chain);
        print_page(session, &page, reporter, debug, wait, debug_on).map_err(located)?;
        if let Some(place_of) = progress
            && let Some(label) = job
                .joined
                .map(|strips| done_strip(strips, index))
                .or_else(|| done_label(place_of, section, sections, several))
        {
            reporter.report(Event::LabelDone {
                label,
                printed: wait,
            });
        }
        new_job = reference && strips.several() && cut_after;
    }
    Ok(Outcome::Printed { pages: total })
}

/// The label that the page of `section` completes for `-v` (FR-EXT-19): its record if the next
/// section belongs to another one, or the copy after its last section; `None` for a single label.
fn done_label(
    place_of: &dyn Fn(u32) -> Option<RecordPlace>,
    section: u32,
    sections: u32,
    copy: Option<(u32, u32)>,
) -> Option<DoneLabel> {
    let last = section + 1 == sections;
    match place_of(section) {
        Some(place) => {
            let next = (!last).then(|| place_of(section + 1)).flatten();
            let complete = next.is_none_or(|next| next.number != place.number);
            complete.then_some(DoneLabel::Record(RecordPlace { copy, ..place }))
        }
        None => copy
            .filter(|_| last)
            .map(|(copy, copies)| DoneLabel::Copies {
                first: copy,
                last: copy,
                of: copies,
            }),
    }
}

/// The copies of the strip `index` (from 0) that is printed as one page (Q-243).
fn done_strip(strips: Strips, index: u32) -> DoneLabel {
    let before = index.saturating_mul(strips.size);
    DoneLabel::Copies {
        first: before.saturating_add(1),
        last: before.saturating_add(strips.size).min(strips.copies),
        of: strips.copies,
    }
}

/// `--auto-cut` or `-C` before the first section (Q-92): auto cut in the first page, and whether
/// to cut first instead. In strips of several copies without `ESC i A` the first page must not
/// cut, so a cut of its own comes before the strips (FR-OUT-05, Q-123 (2)).
fn precut(
    settings: &Settings,
    request: &LabelRequest,
    device: &DeviceInfo,
    strips: Strips,
    cut_each: Option<u8>,
) -> (bool, bool) {
    let precut = settings.precut || request.cut_before;
    if precut
        && strips.several()
        && cut_each.is_none()
        && device.flags.contains(DeviceFlags::HAS_PRECUT)
    {
        return (false, true);
    }
    (precut, false)
}

/// Cuts at once (FR-CUT): one white raster line of `print_width`, then 1A (E26).
fn cut(
    session: &mut Session<'_>,
    pages: &PageInput,
    settings: &Settings,
    reporter: &mut dyn Reporter,
    debug: &RefCell<Vec<String>>,
    wait: bool,
) -> Result<(), PrinterError> {
    let image = RasterImage::blank(1, pages.tape_px);
    // A cut of its own is a full cut (FR-PRN-09).
    let page = Page {
        half_cut: false,
        ..pages.page(&image, 0, false, settings.chain, false, None)
    };
    print_page(session, &page, reporter, debug, wait, settings.debug).map_err(|error| match error {
        PrinterError::Print(inner) | PrinterError::TooLarge(inner) => PrinterError::Cut(inner),
        other => other,
    })
}

#[allow(clippy::struct_excessive_bools)] // independent switches of the request
struct PageInput {
    tape_px: u32,
    media_type: u8,
    width_mm: u8,
    high_resolution: bool,
    compress: bool,
    half_cut: bool,
    compensate_cut: bool,
}

impl PageInput {
    /// `--compress`, `--halfcut` and `--compensate-cut` where the device has them, with their
    /// warnings (FR-PRN-08, FR-PRN-09, FR-PRN-10).
    fn switches(
        &mut self,
        settings: &Settings,
        device: &DeviceInfo,
        profile: Profile,
        reporter: &mut dyn Reporter,
    ) {
        self.compress = compress(settings, device, profile, reporter);
        self.half_cut = half_cut(settings, device, reporter);
        self.compensate_cut = compensate_cut(settings, device, reporter);
    }

    /// `--compensate-cut` (FR-PRN-10): if the pages of `job` are sent with auto cut, each gets
    /// the raster line twice that the printer loses when it stops to cut, unless the page ends
    /// before that place or would get longer than `maximum` (FR-PRN-06).
    fn compensated(
        &self,
        mut job: JobPages,
        precut: bool,
        margin: Option<u16>,
        maximum: u32,
    ) -> JobPages {
        if !self.compensate_cut || !(precut || job.auto_cut()) {
            return job;
        }
        let (place, count) = if self.high_resolution {
            LOST_LINES_HIGH_RESOLUTION
        } else {
            LOST_LINE
        };
        // A place in the margin needs no compensation.
        let Some(line) = place.checked_sub(margin.map_or(DEFAULT_MARGIN_DOTS, u32::from)) else {
            return job;
        };
        for image in &mut job.images {
            let doubled = image.with_lines_doubled(line, count);
            if doubled.length() <= maximum {
                *image = doubled;
            }
        }
        job
    }

    fn page<'i>(
        &self,
        image: &'i RasterImage,
        index: u32,
        continued: bool,
        chain: bool,
        precut: bool,
        margin_dots: Option<u16>,
    ) -> Page<'i> {
        Page {
            image,
            tape_px: self.tape_px,
            media_type: self.media_type,
            width_mm: self.width_mm,
            first: index == 0,
            continued,
            chain,
            precut,
            auto_cut: false,
            margin_dots,
            high_resolution: self.high_resolution,
            cut_each: None,
            compress: self.compress,
            half_cut: self.half_cut,
        }
    }
}

fn print_page(
    session: &mut Session<'_>,
    page: &Page<'_>,
    reporter: &mut dyn Reporter,
    debug: &RefCell<Vec<String>>,
    wait: bool,
    debug_on: bool,
) -> Result<(), PrinterError> {
    let device = *session.device();
    if page.image.height() <= page.tape_px {
        reporter.report(Event::ImageSize {
            length: page.image.length(),
            height: page.image.height(),
        });
        if debug_on {
            reporter.report(Event::Offset {
                max_px: device.max_px,
                offset: raster::offset(device.max_px, page.image.height(), device.pin_offset),
            });
        }
    }
    let result = match session.print_page(page) {
        Ok(printing) if wait => printing.wait_completed(),
        Ok(printing) => {
            printing.without_waiting();
            Ok(())
        }
        Err(error) => Err(error),
    };
    flush(reporter, debug);
    result.map_err(|error| match error {
        PrintError::ImageTooLarge { .. } => PrinterError::TooLarge(error),
        other => PrinterError::Print(other),
    })
}

/// A printer of the device table on USB (FR-USB-01, FR-EXT-02 `--list-connected-usb`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectedPrinter {
    /// Model name.
    pub name: &'static str,
    /// USB bus; 0 on Windows (FR-PLT-01).
    pub bus: u8,
    /// Device address.
    pub address: u8,
    /// Serial number, if the device has one.
    pub serial: Option<String>,
    /// In P-Lite mode (`FLAG_PLITE`).
    pub plite: bool,
    /// Different raster transfer (`FLAG_UNSUP_RASTER`).
    pub unsupported: bool,
    /// USB vendor and product ID (FR-EXT-19).
    pub usb_id: (u16, u16),
    /// Whether this user may use the device node (Linux, FR-EXT-19); `None` where not checked.
    pub access: Option<bool>,
}

impl ConnectedPrinter {
    fn new(device: &DeviceInfo, usb: &UsbDeviceInfo) -> Self {
        Self {
            name: device.name,
            bus: usb.bus,
            address: usb.address,
            serial: usb.serial.clone(),
            plite: device.flags.contains(DeviceFlags::PLITE),
            unsupported: device.flags.contains(DeviceFlags::UNSUP_RASTER),
            usb_id: (usb.vendor_id, usb.product_id),
            access: usb.access,
        }
    }
}

/// The printers of the device table on USB, in the order of the enumeration
/// (`--list-connected-usb`, FR-EXT-02).
///
/// # Errors
/// [`PrinterError::Enumerate`] if the enumeration failed.
pub fn list_connected(
    discovery: &mut dyn DeviceDiscovery,
) -> Result<Vec<ConnectedPrinter>, PrinterError> {
    let devices = discovery.devices().map_err(PrinterError::Enumerate)?;
    Ok(devices
        .iter()
        .filter_map(|usb| {
            find_by_usb_id(usb.vendor_id, usb.product_id)
                .map(|device| ConnectedPrinter::new(device, usb))
        })
        .collect())
}

/// How long the list of the paired devices may take (Q-230 (6)).
const PAIRED_LIMIT: Duration = Duration::from_secs(2);

/// The paired printers (`--list-bluetooth`, FR-EXT-14): the devices whose name starts with a model
/// of the device table; does not connect to them.
///
/// # Errors
/// [`PrinterError::ListPaired`] if the devices cannot be listed, [`PrinterError::NoPairedPrinter`]
/// if there is no printer among them.
pub fn list_paired(
    connector: &mut dyn BluetoothConnector,
) -> Result<Vec<PairedDevice>, PrinterError> {
    list_paired_within(connector, PAIRED_LIMIT)
}

/// [`list_paired`] that gives up after `limit`, for the shell completion (FR-EXT-12).
///
/// # Errors
/// As [`list_paired`].
pub fn list_paired_within(
    connector: &mut dyn BluetoothConnector,
    limit: Duration,
) -> Result<Vec<PairedDevice>, PrinterError> {
    let mut devices = connector.paired(limit).map_err(PrinterError::ListPaired)?;
    devices.retain(|device| model_of_bluetooth_name(&device.name).is_some());
    if devices.is_empty() {
        return Err(PrinterError::NoPairedPrinter);
    }
    Ok(devices)
}

/// The state of every printer of `--list-bluetooth -v` from BlueZ, without connecting to it
/// (FR-EXT-19); `None` for one whose state cannot be read. Each query gives up after the limit
/// of the list (Q-230 (6)).
pub fn paired_states(
    connector: &mut dyn BluetoothConnector,
    printers: &[PairedDevice],
) -> Vec<Option<PairedState>> {
    printers
        .iter()
        .map(|printer| connector.paired_state(&printer.address, PAIRED_LIMIT).ok())
        .collect()
}

/// Connects to the printer on the given RFCOMM channel or searches it (FR-BT-01, FR-BT-03);
/// returns the channel used as well.
fn open_rfcomm(
    devices: &mut Devices<'_>,
    (address, model): (String, &'static DeviceInfo),
    channel: BtChannel,
    settings: &Settings,
    debug: &RefCell<Vec<String>>,
    reporter: &mut dyn Reporter,
) -> Result<(DeviceInfo, Box<dyn Transport>, u32), PrinterError> {
    match channel {
        BtChannel::Fixed(channel) => {
            let (device, transport) =
                open_bluetooth(devices.bluetooth, &address, channel, model, reporter)?;
            Ok((device, transport, channel))
        }
        BtChannel::Auto => {
            let probe = Probe {
                clock: devices.clock,
                debug,
                enabled: settings.debug,
                timeout_s: settings.status_timeout(model),
            };
            let (channel, transport) =
                search_channel(devices.bluetooth, &address, model, &probe, reporter)?;
            Ok((*model, transport, channel))
        }
    }
}

/// Address and device profile of the Bluetooth printer (FR-BT-02); with `auto` those of the only
/// paired printer, where a `model` given takes precedence over its name (FR-EXT-16).
fn bluetooth_printer(
    connector: &mut dyn BluetoothConnector,
    address: &BtAddress,
    model: Option<&'static DeviceInfo>,
) -> Result<(String, &'static DeviceInfo), PrinterError> {
    let (address, name) = match address {
        BtAddress::Fixed(address) => (address.clone(), DEFAULT_MODEL),
        BtAddress::Auto => {
            let printers = list_paired(connector)?;
            let [printer] = printers.as_slice() else {
                return Err(PrinterError::SeveralPairedPrinters(printers));
            };
            let name = model_of_bluetooth_name(&printer.name).unwrap_or(DEFAULT_MODEL);
            (printer.address.clone(), name)
        }
    };
    // `None`: a model that cannot be printed with
    let model = model.or_else(|| find_by_name(name));
    Ok((address, model.ok_or(PrinterError::UnsupportedRaster)?))
}

/// Whether `serial` matches the device; ASCII case is ignored (Windows writes the instance ID
/// in lower case into the device path, FR-EXT-02).
fn serial_matches(usb: &UsbDeviceInfo, serial: &str) -> bool {
    usb.serial
        .as_deref()
        .is_some_and(|own| own.eq_ignore_ascii_case(serial))
}

/// Finds the first device of the table (FR-USB-01), with `--usb-serial` the first one with this
/// serial number (FR-EXT-02), and opens it.
fn open_usb(
    discovery: &mut dyn DeviceDiscovery,
    serial: Option<&str>,
    reporter: &mut dyn Reporter,
) -> Result<(DeviceInfo, Box<dyn Transport>), PrinterError> {
    let devices = discovery.devices().map_err(PrinterError::Enumerate)?;
    for usb in devices {
        let Some(device) = find_by_usb_id(usb.vendor_id, usb.product_id) else {
            continue;
        };
        reporter.report(Event::Found(ConnectedPrinter::new(device, &usb)));
        // Before the P-Lite and unsupported checks, as C (Q-112 (3)).
        if serial.is_some_and(|serial| !serial_matches(&usb, serial)) {
            continue;
        }
        if device.flags.contains(DeviceFlags::PLITE) {
            return Err(PrinterError::PLite);
        }
        if device.flags.contains(DeviceFlags::UNSUP_RASTER) {
            return Err(PrinterError::UnsupportedRaster);
        }
        let transport = discovery.open(&usb).map_err(|error| PrinterError::Open {
            name: device.name,
            error,
        })?;
        return Ok((*device, transport));
    }
    Err(serial.map_or(PrinterError::NotFound, |serial| {
        PrinterError::SerialNotFound(serial.to_owned())
    }))
}

/// Connects over RFCOMM with the device profile of `--model` (FR-BT-01, FR-BT-02).
fn open_bluetooth(
    connector: &mut dyn BluetoothConnector,
    address: &str,
    channel: u32,
    model: &'static DeviceInfo,
    reporter: &mut dyn Reporter,
) -> Result<(DeviceInfo, Box<dyn Transport>), PrinterError> {
    report_untested(model, reporter);
    reporter.report(Event::Connecting {
        address: address.to_owned(),
        channel,
    });
    let connect_error = |error| PrinterError::Connect {
        address: address.to_owned(),
        channel,
        error,
    };
    let rfcomm_channel = u8::try_from(channel).map_err(|_| {
        connect_error(TransportError::Io(format!(
            "invalid RFCOMM channel {channel}"
        )))
    })?;
    let transport = connector
        .connect(address, rfcomm_channel)
        .map_err(connect_error)?;
    Ok((*model, transport))
}

/// What a channel probe needs besides the connector (FR-BT-03).
struct Probe<'a> {
    clock: &'a dyn Clock,
    debug: &'a RefCell<Vec<String>>,
    enabled: bool,
    timeout_s: u32,
}

/// `-N auto` (FR-BT-03): tries channels 1–30 until one answers the status request (init and
/// `ESC i S` as in the normal run) and returns it with its open connection. A refused connection,
/// a missing or invalid status go on to the next channel (Q-81); any other connection error
/// stops. Each channel waits at least 1 s, also with `--timeout 0` (Q-80).
fn search_channel(
    connector: &mut dyn BluetoothConnector,
    address: &str,
    model: &'static DeviceInfo,
    probe: &Probe<'_>,
    reporter: &mut dyn Reporter,
) -> Result<(u32, Box<dyn Transport>), PrinterError> {
    report_untested(model, reporter);
    let timeout_s = probe.timeout_s.max(1);
    for rfcomm_channel in AUTO_BT_CHANNELS {
        let channel = u32::from(rfcomm_channel);
        reporter.report(Event::Connecting {
            address: address.to_owned(),
            channel,
        });
        let mut transport = match connector.connect(address, rfcomm_channel) {
            Ok(transport) => transport,
            Err(TransportError::Refused(_)) => continue,
            Err(error) => {
                return Err(PrinterError::Connect {
                    address: address.to_owned(),
                    channel,
                    error,
                });
            }
        };
        let answered = {
            let mut observer = DebugSink {
                lines: probe.debug,
                enabled: probe.enabled,
            };
            let (mut session, _) =
                Session::start(transport.as_mut(), probe.clock, &mut observer, *model);
            session.request_status(timeout_s).is_ok()
        };
        flush(reporter, probe.debug);
        if answered {
            reporter.report(Event::FoundChannel(channel));
            return Ok((channel, transport));
        }
        let _ = transport.close();
    }
    Err(PrinterError::NoChannel)
}

/// Warning for Bluetooth models other than the tested one (FR-BT-02).
fn report_untested(model: &DeviceInfo, reporter: &mut dyn Reporter) {
    if model.name != TESTED_BLUETOOTH_MODEL {
        reporter.report(Event::UntestedBluetoothModel(model.name));
    }
}

fn open_bluetooth_port(
    connector: &mut dyn BluetoothConnector,
    port: &str,
    model: &'static DeviceInfo,
    reporter: &mut dyn Reporter,
) -> Result<(DeviceInfo, Box<dyn Transport>), PrinterError> {
    report_untested(model, reporter);
    reporter.report(Event::ConnectingPort(port.to_owned()));
    let failed = |error| PrinterError::OpenPort {
        port: port.to_owned(),
        error,
    };
    if is_incoming_port(connector, port) {
        return Err(failed(TransportError::Io(
            "incoming port, use the outgoing port".to_owned(),
        )));
    }
    let transport = connector.open_port(port).map_err(failed)?;
    Ok((*model, transport))
}

/// Windows accepts no data on the incoming port of a paired printer, so every write would wait
/// for its timeout (Q-164). `COM4` and `\\.\COM4` are the same port. If the ports cannot be
/// listed, opening the port decides.
fn is_incoming_port(connector: &mut dyn BluetoothConnector, port: &str) -> bool {
    let name = port.strip_prefix(r"\\.\").unwrap_or(port);
    connector.ports().is_ok_and(|ports| {
        ports.iter().any(|known| {
            known.kind == SerialPortKind::BluetoothIncoming && known.name.eq_ignore_ascii_case(name)
        })
    })
}

/// The only model tested over Bluetooth (FR-BT-02).
const TESTED_BLUETOOTH_MODEL: &str = "PT-P710BT";

/// Printable pixels of the tape: tape table by dpi, at most `max_px` (FR-USB-03).
fn tape_width_px(device: &DeviceInfo, status: &Status, reporter: &mut dyn Reporter) -> u32 {
    let width_mm = status.media_width_mm();
    let Some(info) = tape::find_by_mm(width_mm) else {
        // Without a tape there is nothing to report (Q-151).
        if width_mm != 0 || status.errors() & error_bit::NO_MEDIA == 0 {
            reporter.report(Event::UnknownTapeWidth(width_mm));
        }
        return 0;
    };
    printable_px(device, info, reporter)
}

/// Printable pixels of `tape` in `device`, at most the print head.
fn printable_px(device: &DeviceInfo, tape: &TapeInfo, reporter: &mut dyn Reporter) -> u32 {
    let px = tape.px(device.dpi).unwrap_or_else(|| {
        reporter.report(Event::UnsupportedDpi(device.dpi));
        0
    });
    u32::from(px.min(device.max_px))
}

/// The label for `--tape-width`: as if `tape` (laminated) were inserted in `device`
/// (FR-OUT-02, Q-190).
pub(crate) fn inserted_tape(
    settings: &Settings,
    device: &DeviceInfo,
    tape: &'static TapeInfo,
    reporter: &mut dyn Reporter,
) -> (Across, Lengths, Tape) {
    let media = Media::inserted(tape);
    let print_width = printable_px(device, tape, reporter);
    let resolution = resolution(settings, device, media.media_type, reporter);
    let across = across(settings, device, media, print_width, reporter);
    let minimum = minimum_label(device, Profile::of(device), None, resolution.along);
    let lengths = Lengths::new(resolution, minimum, Some(media.media_type));
    let shown = Shown {
        device,
        media,
        across,
        resolution,
    };
    (across, lengths, shown.tape())
}

/// The tape in the printer.
#[derive(Debug, Clone, Copy)]
#[allow(clippy::struct_field_names)] // `media_type` as in the Brother reference
struct Media {
    /// `None` without a tape or with an unknown one.
    tape: Option<&'static TapeInfo>,
    /// Media type as in the status.
    media_type: u8,
    /// Colors of text and tape as in the status.
    colors: Option<(u8, u8)>,
}

impl Media {
    fn of(status: &Status) -> Self {
        Self {
            tape: tape::find_by_mm(status.media_width_mm()),
            media_type: status.media_type(),
            colors: Some((status.text_color(), status.tape_color())),
        }
    }

    /// `tape` for `--tape-width`: laminated.
    fn inserted(tape: &'static TapeInfo) -> Self {
        Self {
            tape: Some(tape),
            media_type: MEDIA_TYPE_LAMINATED,
            colors: None,
        }
    }

    /// The tape if its width in dots counts, i.e. not heat shrink tube (FR-OUT-08).
    fn flat_tape(self) -> Option<&'static TapeInfo> {
        self.tape.filter(|_| !tape::is_heat_shrink(self.media_type))
    }
}

/// Every label with the white raster lines of [`margin_lines`], for models that take `--margin`
/// (FR-PRN-05, Q-142).
fn with_margin_lines(
    labels: Vec<Bitmap>,
    margin: Option<Ends>,
    profile: Profile,
    dpi: u32,
) -> Vec<Bitmap> {
    match margin.filter(|_| profile.is_reference()) {
        Some(margin) => labels
            .iter()
            .map(|label| margin_lines(label, margin, dpi))
            .collect(),
        None => labels,
    }
}

/// The margin sent with `ESC i d` (ref. 4): the smaller of the two ends (Q-142).
fn printer_margin(margin: Ends, dpi: u32) -> u32 {
    let (before, after) = margin.to_px(dpi);
    before.min(after)
}

/// `label` with white raster lines for the part of `--margin` beyond the printer margin: at the
/// start for a larger margin before the label, at the end for a larger one after it (FR-PRN-05,
/// Q-142).
fn margin_lines(label: &Bitmap, margin: Ends, dpi: u32) -> Bitmap {
    let (before, after) = margin.to_px(dpi);
    let common = before.min(after);
    let (start, end) = (before - common, after - common);
    with_columns(label, start, end)
}

/// `--margin` in dots along the tape for reference models; a warning and `None` for the others
/// (FR-PRN-05, FR-PRN-07).
fn margin_dots(
    margin: Option<Ends>,
    device: &DeviceInfo,
    profile: Profile,
    resolution: Resolution,
    reporter: &mut dyn Reporter,
) -> Option<u16> {
    let margin = margin?;
    if !profile.is_reference() {
        reporter.report(Event::MarginIgnored(device.name));
        return None;
    }
    // 127 mm at 720 dpi is 3600 dots, far below u16::MAX (V21).
    Some(u16::try_from(printer_margin(margin, resolution.along)).unwrap_or(u16::MAX))
}

/// `--compress` for reference models; a warning and `false` for the others (FR-PRN-08).
fn compress(
    settings: &Settings,
    device: &DeviceInfo,
    profile: Profile,
    reporter: &mut dyn Reporter,
) -> bool {
    if settings.compress && !profile.is_reference() {
        reporter.report(Event::CompressIgnored(device.name));
        return false;
    }
    settings.compress
}

/// Dots printed beyond each edge of the tape with `--full-width` at 180 dpi, as the tape does not
/// run exactly centred (FR-OUT-08).
const OVERLAP_180: u16 = 2;

/// The label across the tape: its width and overlap (FR-OUT-08) and the strip outside it at each
/// edge of the tape, from where `--vmargin` counts (FR-OUT-06, Q-167).
fn across(
    settings: &Settings,
    device: &DeviceInfo,
    media: Media,
    print_width: u32,
    reporter: &mut dyn Reporter,
) -> Across {
    let (print_width, overlap) = full_width(settings, device, media, print_width, reporter);
    let edge = media
        .flat_tape()
        .map_or(0, |tape| tape.edge(u32::from(device.dpi), print_width));
    Across {
        print_width,
        overlap,
        edge,
        full_width_helps: !settings.full_width
            && device.has_brother_reference()
            && edge > 0
            && print_width < u32::from(device.max_px),
    }
}

/// The width of the label and its overlap at each edge (FR-OUT-08): with `--full-width` the whole
/// tape, at most the print head, and 2 dots of 1/180 inch where the print head has them; otherwise
/// `print_width` without overlap, with a warning if the model or the tape is not known.
fn full_width(
    settings: &Settings,
    device: &DeviceInfo,
    media: Media,
    print_width: u32,
    reporter: &mut dyn Reporter,
) -> (u32, u32) {
    // 0: no tape or an unknown one, already reported (FR-USB-03)
    if !settings.full_width || print_width == 0 {
        return (print_width, 0);
    }
    if !device.has_brother_reference() {
        reporter.report(Event::FullWidthIgnored(device.name));
        return (print_width, 0);
    }
    let full = media.flat_tape().and_then(|tape| match device.dpi {
        360 => tape.full_360,
        _ => tape.full_180,
    });
    let Some(full) = full else {
        reporter.report(Event::FullWidthUnknownTape);
        return (print_width, 0);
    };
    let width = full.min(device.max_px);
    let overlap = (OVERLAP_180 * (device.dpi / 180)).min((device.max_px - width) / 2);
    (u32::from(width), u32::from(overlap))
}

/// `--halfcut` for models with a half cutter; a warning and `false` for the others (FR-PRN-09).
fn half_cut(settings: &Settings, device: &DeviceInfo, reporter: &mut dyn Reporter) -> bool {
    if settings.halfcut && !device.flags.contains(DeviceFlags::HALF_CUT) {
        reporter.report(Event::HalfCutIgnored(device.name));
        return false;
    }
    settings.halfcut
}

/// `--compensate-cut` for models that lose a raster line at the cut; a warning and `false` for
/// the others (FR-PRN-10).
fn compensate_cut(settings: &Settings, device: &DeviceInfo, reporter: &mut dyn Reporter) -> bool {
    if settings.compensate_cut && !device.flags.contains(DeviceFlags::LOSES_LINE_AT_CUT) {
        reporter.report(Event::CompensateCutIgnored(device.name));
        return false;
    }
    settings.compensate_cut
}

/// The resolution of the labels: with `--high-resolution` twice the printer dpi along the tape
/// if the model has it, on laminated tape where its reference requires it; otherwise a warning
/// and the normal resolution (FR-PRN-07).
fn resolution(
    settings: &Settings,
    device: &DeviceInfo,
    media_type: u8,
    reporter: &mut dyn Reporter,
) -> Resolution {
    let dpi = u32::from(device.dpi);
    if !settings.high_resolution {
        return Resolution::square(dpi);
    }
    if !device.flags.contains(DeviceFlags::HIGH_RESOLUTION) {
        reporter.report(Event::HighResolutionIgnored(device.name));
        return Resolution::square(dpi);
    }
    if device
        .flags
        .contains(DeviceFlags::HIGH_RESOLUTION_LAMINATED)
        && media_type != MEDIA_TYPE_LAMINATED
    {
        reporter.report(Event::HighResolutionNeedsLaminated(device.name));
        return Resolution::square(dpi);
    }
    Resolution::high(dpi)
}

/// Adapter render image → protocol raster image (NFR-12).
pub fn raster_image(label: &Bitmap) -> RasterImage {
    RasterImage::from_fn(label.width(), label.height(), |x, y| label.get(x, y))
}

pub(crate) fn forward(reporter: &mut dyn Reporter, events: Vec<RenderEvent>) {
    for event in events {
        reporter.report(Event::Render(event));
    }
}

fn flush(reporter: &mut dyn Reporter, debug: &RefCell<Vec<String>>) {
    let lines: Vec<String> = debug.borrow_mut().drain(..).collect();
    for line in lines {
        reporter.report(Event::Wire(line));
    }
}

/// Collects annotated commands and statuses for `--debug` (NFR-14 decoder, Q-59).
struct DebugSink<'a> {
    lines: &'a RefCell<Vec<String>>,
    enabled: bool,
}

impl Observer for DebugSink<'_> {
    fn sent(&mut self, bytes: &[u8]) {
        if self.enabled && !pt_print_protocol::command::is_raster_line(bytes) {
            self.lines
                .borrow_mut()
                .extend(pt_print_protocol::command::annotate_write(bytes));
        }
    }

    fn received(&mut self, status: &Status) {
        if self.enabled {
            self.lines
                .borrow_mut()
                .push(pt_print_protocol::command::annotate_read(status.raw()));
        }
    }

    fn discarded(&mut self, bytes: &[u8]) {
        if self.enabled {
            self.lines.borrow_mut().push(format!(
                "dropped: {}",
                pt_print_protocol::command::annotate_read(bytes)
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FR-INF-02, FR-EXT-19: the options and properties of `--list-supported -v` follow the
    /// device table (appendix A).
    #[test]
    fn fr_inf_02_supported_models() {
        let models = supported_models();
        assert_eq!(models.len(), 28, "33 entries without the 5 in P-Lite mode");
        let model = |name: &str| models.iter().find(|model| model.name == name).unwrap();
        let p710 = model("PT-P710BT");
        assert_eq!((p710.vendor_id, p710.product_id), (0x04f9, 0x20af));
        assert_eq!((p710.dpi, p710.print_head_px), (180, 128));
        assert_eq!(p710.minimum.map(|minimum| minimum.px), Some(146));
        assert_eq!(
            p710.options,
            [
                OptionId::AutoCut,
                OptionId::HighResolution,
                OptionId::Compress,
                OptionId::CompensateCut,
                OptionId::Margin
            ]
        );
        let p900 = model("PT-P900");
        assert!(p900.high_resolution_laminated);
        assert_eq!(p900.minimum.map(|minimum| minimum.px), Some(355));
        assert_eq!(model("PT-E560BT").minimum.map(|m| m.px), Some(173));
        assert_eq!(model("PT-2300").minimum, None);
        assert_eq!(model("PT-1230PC").options, Vec::<OptionId>::new());
        let e550 = model("PT-E550W");
        assert!(!e550.supported && e550.options.is_empty());
    }
}
