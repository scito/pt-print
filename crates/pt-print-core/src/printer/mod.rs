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
mod plan;
mod show;

use pt_print_protocol::{
    BluetoothConnector, Clock, DeviceDiscovery, PageSettings, Status, StatusReadError,
    TransportError, tape,
};

use pt_print_protocol::status::StopReason;

use crate::global::Switch;
use crate::output::{PngWritten, Ports, UseCaseError, show, write_labels, write_png};
use crate::preview::MinimumLength;
use crate::request::{Action, KnownWidth, LabelRequest, OutputTarget, PrinterTarget, WidthSource};
use crate::{lp, preview};
use connect::{Connection, connect};
use events::{DebugSink, Session, flush};
use media::{Inserted, Media, resolution};
use models::if_supported;
use pages::{cut, print_pages};
use show::{PrinterLabels, show_inserted};

pub use connect::{
    ConnectedPrinter, list_connected, list_paired, list_paired_within, paired_states,
};
pub use error::PrinterError;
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
    /// Handed to `lp` (FR-LP-01), unless there was nothing to render.
    Spooled,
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
        Action::WritePng {
            path,
            width: WidthSource::Known(width),
        } => {
            preview::check_question(&request.settings, ports)?;
            return write_png(request, path, width, ports, reporter).map(Outcome::Png);
        }
        Action::Preview(width) => {
            // no question, so no terminal needed (Q-238)
            ports.preview.check().map_err(UseCaseError::from)?;
            if let KnownWidth::Tape { tape, model } = width {
                show_inserted(request, model, tape, ports, reporter)?;
            } else {
                show(request, width, ports, reporter)?;
            }
            return Ok(Outcome::Shown);
        }
        Action::Print(OutputTarget::Lp(lp)) => {
            preview::check_question(&request.settings, ports)?;
            return lp::print(request, lp, ports, reporter).map(|()| Outcome::Spooled);
        }
    };
    // FR-PRV-01: before any output, so before the printer is opened.
    if matches!(request.action, Action::WritePng { .. } | Action::Print(_)) {
        preview::check_question(&request.settings, ports)?;
    }
    let Connection {
        device,
        mut transport,
        channel,
    } = connect(target, &request.settings, devices, reporter)?;
    let sink = DebugSink::new(request.settings.switches.is_on(Switch::Debug));
    let (mut session, init_error) = Session::start(transport.as_mut(), devices.clock, sink, device);
    if let Some(error) = init_error {
        reporter.report(Event::InitFailed(error));
    }
    let bluetooth = !matches!(target, PrinterTarget::Usb);
    let result = run_session(request, &mut session, bluetooth, ports, reporter)
        .map_err(|error| without_status(error, target, channel));
    flush(&mut session, reporter);
    let _ = session.close();
    result
}

/// No status reply over Bluetooth names the channel or the port: a wrong channel or a second
/// connection both end there (device tests B1, B7, B10).
fn without_status(
    error: UseCaseError,
    target: &PrinterTarget,
    channel: Option<u32>,
) -> UseCaseError {
    let UseCaseError::Printer(PrinterError::Status(status)) = error else {
        return error;
    };
    let no_reply = matches!(status, StatusReadError::Timeout(_));
    match (target, channel) {
        (PrinterTarget::Bluetooth { .. }, Some(channel)) if no_reply => {
            PrinterError::BluetoothNoStatus {
                error: status,
                channel,
            }
        }
        // A serial port that accepts no data fails when the request is sent (Q-164).
        (PrinterTarget::BluetoothPort { port, .. }, _)
            if no_reply || status == StatusReadError::Transport(TransportError::Timeout) =>
        {
            PrinterError::BluetoothPortNoStatus {
                error: status,
                port: port.clone(),
            }
        }
        _ => PrinterError::Status(status),
    }
    .into()
}

/// The status before the job (FR-USB-03); an error, a turned off printer or an invalid status
/// type ends the job. `--info` shows the error bits instead, and `-w` goes on if the tape width is
/// known (Q-151).
fn printer_status(
    session: &mut Session<'_>,
    request: &LabelRequest,
    reporter: &mut dyn Reporter,
) -> Result<Status, PrinterError> {
    let timeout = request.settings.status_timeout(session.device());
    let status = session
        .request_status(timeout)
        .map_err(PrinterError::Status);
    flush(session, reporter);
    let status = status?;
    let tolerated = status.errors() != 0
        && match request.action {
            Action::Info(_) => true,
            Action::WritePng { .. } => tape::find_by_mm(status.media_width_mm()).is_some(),
            _ => false,
        };
    match status.check() {
        Err(StopReason::Reported(_)) if tolerated => Ok(status),
        checked => Ok(checked.map(|_| status)?),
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
        required: required.width_mm,
    })
}

fn run_session(
    request: &LabelRequest,
    session: &mut Session<'_>,
    bluetooth: bool,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<Outcome, UseCaseError> {
    let settings = &request.settings;
    let status = printer_status(session, request, reporter)?;
    let device = *session.device();
    let media = Media::of(&device, &status, reporter);
    match &request.action {
        Action::Info(_) => {
            return Ok(Outcome::Info(InfoReport {
                dpi: device.dpi,
                max_px: device.max_px,
                tape_px: media.print_width,
                minimum: minimum_label(&device, settings.margin, u32::from(device.dpi)),
                status,
            }));
        }
        Action::WritePng { path, .. } => {
            check_tape(request, &status)?;
            let resolution = resolution(settings, &device, media.media_type, reporter);
            let surface = Inserted::new(request, &device, media, resolution, reporter).surface;
            return write_labels(request, path, surface, ports, reporter).map(Outcome::Png);
        }
        _ => {}
    }
    // Ref. 1 (3): print only if no error is reported (Q-56).
    if let Some(text) = pt_print_protocol::status::error_text(status.errors()) {
        return Err(PrinterError::NotReady(StopReason::Reported(text)).into());
    }
    let pages = PageSettings {
        tape_px: media.print_width,
        media_type: status.media_type(),
        width_mm: status.media_width_mm(),
        chain: settings.switches.is_on(Switch::Chain),
        ..PageSettings::default()
    };
    if let Action::Cut(_) = request.action {
        // Bluetooth always waits for the end of printing (FR-STS-02).
        let wait = bluetooth || device.profile.is_reference();
        cut(session, pages, wait, reporter)?;
        return Ok(Outcome::Cut);
    }
    check_tape(request, &status)?;
    let resolution = resolution(settings, &device, media.media_type, reporter);
    let mut supported = |switch: Switch| {
        let given = settings.switches.is_on(switch);
        if_supported(given, switch.option(), &device, reporter)
    };
    let mut pages = PageSettings {
        high_resolution: resolution.stretch() > 1,
        compress: supported(Switch::Compress),
        half_cut: supported(Switch::Halfcut),
        ..pages
    };
    let compensate = supported(Switch::CompensateCut);
    let inserted = Inserted::new(request, &device, media, resolution, reporter);
    let across = inserted.surface.across;
    pages.tape_px = across.print_width + 2 * across.overlap;
    let Some(mut labels) = PrinterLabels::new(request, inserted, ports, reporter)? else {
        return Ok(Outcome::Printed { pages: 0 });
    };
    preview::confirm(settings, || labels.preview(), &labels.lengths, ports)?;
    if compensate {
        let maximum = labels.lengths.maximum.dots;
        labels.plan.compensate(resolution, labels.margin, maximum);
    }
    if !settings.switches.is_on(Switch::Preview) {
        reporter.report(Event::LabelLengths(labels.lengths.clone()));
    }
    print_pages(session, &labels, pages, bluetooth, reporter)
}
