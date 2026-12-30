// SPDX-License-Identifier: GPL-3.0-only
//! The tape in the printer: its width in dots, the label across it and the resolution (FR-USB-03,
//! FR-OUT-08, FR-PRN-07).

use pt_print_protocol::device::DeviceFlags;
use pt_print_protocol::session::Profile;
use pt_print_protocol::status::{MEDIA_TYPE_LAMINATED, error_bit};
use pt_print_protocol::{DeviceInfo, Status, TapeInfo, tape};
use pt_print_render::Resolution;

use super::events::{Event, Reporter};
use super::margins::minimum_label;
use super::show::Shown;
use crate::output::{Across, Lengths};
use crate::preview::Tape;
use crate::request::Settings;

/// Printable pixels of the tape: tape table by dpi, at most `max_px` (FR-USB-03).
pub(super) fn tape_width_px(
    device: &DeviceInfo,
    status: &Status,
    reporter: &mut dyn Reporter,
) -> u32 {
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
pub(super) struct Media {
    /// `None` without a tape or with an unknown one.
    pub(super) tape: Option<&'static TapeInfo>,
    /// Media type as in the status.
    pub(super) media_type: u8,
    /// Colors of text and tape as in the status.
    pub(super) colors: Option<(u8, u8)>,
}

impl Media {
    pub(super) fn of(status: &Status) -> Self {
        Self {
            tape: tape::find_by_mm(status.media_width_mm()),
            media_type: status.media_type(),
            colors: Some((status.text_color(), status.tape_color())),
        }
    }

    /// `tape` for `--tape-width`: laminated.
    pub(super) fn inserted(tape: &'static TapeInfo) -> Self {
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

/// Dots printed beyond each edge of the tape with `--full-width` at 180 dpi, as the tape does not
/// run exactly centred (FR-OUT-08).
const OVERLAP_180: u16 = 2;

/// The label across the tape: its width and overlap (FR-OUT-08) and the strip outside it at each
/// edge of the tape, from where `--vmargin` counts (FR-OUT-06, Q-167).
pub(super) fn across(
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
