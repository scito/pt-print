// SPDX-License-Identifier: GPL-3.0-only
//! Use cases with a printer (FR-USB-01…03, FR-STS-01/02, FR-PRN, FR-CUT, FR-INF-01, FR-OUT-02/03).
//!
//! [`execute`] runs any [`LabelRequest`]: it finds and opens the printer, starts the session,
//! reads the status, and then shows the info, cuts, writes the PNG in the printer's tape width or
//! prints. Everything the user should see is passed to a [`Reporter`] as an [`Event`]; the CLI
//! decides about wording and streams.

mod connect;
mod error;
mod events;
mod margins;
mod media;
mod models;
mod pages;
mod show;

use std::cell::RefCell;

use pt_print_protocol::session::{Profile, Session, StatusReadError};
use pt_print_protocol::{
    BluetoothConnector, Clock, DeviceDiscovery, DeviceInfo, Status, StatusKind, TransportError,
    tape,
};
use pt_print_render::{Ends, Resolution};

use crate::lp::Spooled;
use crate::output::{
    Lengths, PngWritten, Ports, UseCaseError, images, render, show, write_labels, write_png,
};
use crate::preview::MinimumLength;
use crate::records::RecordPlace;
use crate::request::{Action, LabelRequest, OutputTarget, PrinterTarget, WidthSource};
use crate::{lp, preview};
use connect::{bluetooth_printer, open_bluetooth_port, open_rfcomm, open_usb};
use events::{DebugSink, flush};
use margins::{margin_dots, with_margin_lines};
use media::{Media, across, resolution, tape_width_px};
use pages::{Cutting, PageInput, Plan, cut, print_pages};
use show::{Shown, show_inserted};

pub use connect::{
    ConnectedPrinter, list_connected, list_paired, list_paired_within, paired_states,
};
pub use error::PrinterError;
pub(crate) use events::forward;
pub use events::{DoneLabel, Event, Reporter};
pub(crate) use margins::minimum_label;
pub(crate) use media::inserted_tape;
pub use models::{PrinterModel, supported_models};
pub use pages::raster_image;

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
