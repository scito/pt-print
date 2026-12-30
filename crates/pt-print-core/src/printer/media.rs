// SPDX-License-Identifier: GPL-3.0-only
//! The tape in the printer: its width in dots, the label across it and the resolution (FR-USB-03,
//! FR-OUT-08, FR-PRN-07).

use pt_print_protocol::device::DeviceFlags;
use pt_print_protocol::status::{MEDIA_TYPE_LAMINATED, error_bit};
use pt_print_protocol::{DeviceInfo, Status, TapeInfo, tape};
use pt_print_render::{Ends, Resolution};

use super::events::{Event, Reporter};
use super::margins::minimum_label;
use super::models::{if_supported, supports};
use crate::OptionId;
use crate::global::Switch;
use crate::output::{Across, Lengths, Surface};
use crate::preview::{self, Tape};
use crate::request::{Action, LabelRequest, Settings};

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
pub(crate) fn inserted_tape<'a>(
    request: &LabelRequest,
    device: &'a DeviceInfo,
    tape: &'static TapeInfo,
    reporter: &mut dyn Reporter,
) -> Inserted<'a> {
    let media = Media::inserted(device, tape, reporter);
    let resolution = resolution(&request.settings, device, media.media_type, reporter);
    Inserted::new(request, device, media, resolution, reporter)
}

/// The tape in a printer and what the labels are rendered for.
pub(crate) struct Inserted<'a> {
    pub(super) device: &'a DeviceInfo,
    pub surface: Surface,
}

impl<'a> Inserted<'a> {
    pub(super) fn new(
        request: &LabelRequest,
        device: &'a DeviceInfo,
        media: Media,
        resolution: Resolution,
        reporter: &mut dyn Reporter,
    ) -> Self {
        let across = across(&request.settings, device, media, reporter);
        let minimum = minimum_label(device, printer_margins(request), resolution.along);
        let heat_shrink = tape::is_heat_shrink(media.media_type);
        let tape = Tape {
            model: Some(device.name),
            colors: media
                .colors
                .and_then(|(text, tape)| preview::colors(text, tape)),
            ..Tape::new(media.tape, heat_shrink, across.edge)
        };
        let surface = Surface {
            across,
            lengths: Lengths::new(resolution, minimum, Some(media.media_type)),
            tape,
        };
        Self { device, surface }
    }
}

/// `--margin` for the printer; with `-w` it is a part of the image instead (Q-191 (4)).
fn printer_margins(request: &LabelRequest) -> Option<Ends> {
    match request.action {
        Action::WritePng { .. } => None,
        _ => request.settings.margin,
    }
}

/// The tape in the printer.
#[derive(Debug, Clone, Copy)]
#[allow(clippy::struct_field_names)] // `media_type` as in the Brother reference
pub(super) struct Media {
    /// `None` without a tape or with an unknown one.
    pub(super) tape: Option<&'static TapeInfo>,
    /// Printable pixels of the tape: tape table by dpi, at most the print head (FR-USB-03).
    pub(super) print_width: u32,
    /// Media type as in the status.
    pub(super) media_type: u8,
    /// Colors of text and tape as in the status.
    pub(super) colors: Option<(u8, u8)>,
}

impl Media {
    /// The tape of the status; an unknown width is reported (FR-USB-03).
    pub(super) fn of(device: &DeviceInfo, status: &Status, reporter: &mut dyn Reporter) -> Self {
        let width_mm = status.media_width_mm();
        let tape = tape::find_by_mm(width_mm);
        // Without a tape there is nothing to report (Q-151).
        if tape.is_none() && (width_mm != 0 || status.errors() & error_bit::NO_MEDIA == 0) {
            reporter.report(Event::UnknownTapeWidth(width_mm));
        }
        Self {
            tape,
            print_width: tape.map_or(0, |tape| printable_px(device, tape, reporter)),
            media_type: status.media_type(),
            colors: Some((status.text_color(), status.tape_color())),
        }
    }

    /// `tape` for `--tape-width`: laminated.
    fn inserted(device: &DeviceInfo, tape: &'static TapeInfo, reporter: &mut dyn Reporter) -> Self {
        Self {
            tape: Some(tape),
            print_width: printable_px(device, tape, reporter),
            media_type: MEDIA_TYPE_LAMINATED,
            colors: None,
        }
    }

    /// The tape if its width in dots counts, i.e. not heat shrink tube (FR-OUT-08).
    fn flat_tape(self) -> Option<&'static TapeInfo> {
        self.tape.filter(|_| !tape::is_heat_shrink(self.media_type))
    }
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
    reporter: &mut dyn Reporter,
) -> Across {
    let (print_width, overlap) = full_width(settings, device, media, reporter);
    let edge = media
        .flat_tape()
        .map_or(0, |tape| tape.edge(u32::from(device.dpi), print_width));
    Across {
        print_width,
        overlap,
        edge,
        full_width_helps: !settings.switches.is_on(Switch::FullWidth)
            && supports(device, OptionId::FullWidth)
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
    reporter: &mut dyn Reporter,
) -> (u32, u32) {
    let print_width = media.print_width;
    // 0: no tape or an unknown one, already reported (FR-USB-03)
    if !settings.switches.is_on(Switch::FullWidth) || print_width == 0 {
        return (print_width, 0);
    }
    if !if_supported(true, OptionId::FullWidth, device, reporter) {
        return (print_width, 0);
    }
    let dots = media
        .flat_tape()
        .and_then(|tape| tape.at(device.dpi.into()));
    let Some(full) = dots.and_then(|dots| dots.full) else {
        reporter.report(Event::FullWidthUnknownTape);
        return (print_width, 0);
    };
    let width = full.min(device.max_px);
    let overlap = (OVERLAP_180 * (device.dpi / 180)).min((device.max_px - width) / 2);
    (u32::from(width), u32::from(overlap))
}

/// The resolution of the labels: with `--high-resolution` twice the printer dpi along the tape
/// if the model has it, on laminated tape where its reference requires it; otherwise a warning
/// and the normal resolution (FR-PRN-07).
pub(super) fn resolution(
    settings: &Settings,
    device: &DeviceInfo,
    media_type: u8,
    reporter: &mut dyn Reporter,
) -> Resolution {
    let dpi = u32::from(device.dpi);
    let given = settings.switches.is_on(Switch::HighResolution);
    if !if_supported(given, OptionId::HighResolution, device, reporter) {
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
