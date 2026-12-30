// SPDX-License-Identifier: GPL-3.0-only
//! The margins before and after a label and the minimum length (FR-PRN-05, Q-97, Q-103, Q-142).

use pt_print_protocol::DeviceInfo;
use pt_print_protocol::device::DeviceFlags;
use pt_print_protocol::session::Profile;
use pt_print_render::{Bitmap, Ends, Length, Resolution};

use super::events::{Event, Reporter};
use crate::output::with_columns;
use crate::preview::MinimumLength;

/// Margin in dots without a margin command: the printer default, the minimum of the Brother
/// references (14 dots: 2 mm at 180 dpi, 1 mm at 360 dpi; FR-PRN-05, device test, Q-103).
pub(super) const DEFAULT_MARGIN_DOTS: u32 = 14;

/// Margin in dots sent by the `DM` models (`ESC i d 01 00`, E28).
const DM_MARGIN_DOTS: u32 = 1;

/// The shortest label that needs no blank tape after it: the minimum tape length of the device
/// minus both margins (Q-97, Q-103). `None` without a minimum tape length in the device table or
/// if the margins alone are longer. The margin is `--margin` (reference models only, FR-PRN-05),
/// 1 dot for `DM` models (E28), otherwise the printer default. Everything counts in dots at
/// `dpi` along the tape, also the default margin in high resolution (FR-PRN-07).
pub(crate) fn minimum_label(
    device: &DeviceInfo,
    margin: Option<Ends>,
    dpi: u32,
) -> Option<MinimumLength> {
    let tape_cmm = u32::from(device.min_tape_cmm?);
    // the printer margin; a larger end is part of the image (Q-142)
    let margin = match margin {
        Some(margin) if takes_margin(device) => printer_margin(margin, dpi),
        _ => default_margin(device),
    };
    Length::CentiMm(tape_cmm)
        .to_px(dpi)
        .checked_sub(2 * margin)
        .filter(|px| *px > 0)
        .map(|px| MinimumLength { px, tape_cmm })
}

/// The margins before and after a label in dots along the tape: `--margin` on reference models,
/// otherwise the ones the printer keeps by itself.
pub(super) fn margins(device: &DeviceInfo, margin: Option<Ends>, dpi: u32) -> (u32, u32) {
    match margin {
        Some(margin) if takes_margin(device) => margin.to_px(dpi),
        _ => (default_margin(device), default_margin(device)),
    }
}

/// Whether the printer takes `--margin` (`ESC i d`, FR-PRN-05).
fn takes_margin(device: &DeviceInfo) -> bool {
    Profile::of(device).is_reference()
}

/// The margin in dots without a margin command (Q-103, E28).
fn default_margin(device: &DeviceInfo) -> u32 {
    if device.flags.contains(DeviceFlags::D460BT_MAGIC) {
        DM_MARGIN_DOTS
    } else {
        DEFAULT_MARGIN_DOTS
    }
}

/// Every label with the white raster lines of [`margin_lines`], for models that take `--margin`
/// (FR-PRN-05, Q-142).
pub(super) fn with_margin_lines(
    labels: Vec<Bitmap>,
    margin: Option<Ends>,
    device: &DeviceInfo,
    dpi: u32,
) -> Vec<Bitmap> {
    match margin.filter(|_| takes_margin(device)) {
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
pub(super) fn margin_dots(
    margin: Option<Ends>,
    device: &DeviceInfo,
    resolution: Resolution,
    reporter: &mut dyn Reporter,
) -> Option<u16> {
    let margin = margin?;
    if !takes_margin(device) {
        reporter.report(Event::MarginIgnored(device.name));
        return None;
    }
    // 127 mm at 720 dpi is 3600 dots, far below u16::MAX (V21).
    Some(u16::try_from(printer_margin(margin, resolution.along)).unwrap_or(u16::MAX))
}
