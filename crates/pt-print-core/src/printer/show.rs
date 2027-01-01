// SPDX-License-Identifier: GPL-3.0-only
//! The labels of a request as one printer prints and cuts them: the steps that printing and the
//! preview share (FR-PRN, FR-PRV-01).

use pt_print_protocol::device::DeviceFlags;
use pt_print_protocol::{DeviceInfo, TapeInfo};
use pt_print_render::{Bitmap, Label, Length, LostLine, TapePreview};

use super::error::PrinterError;
use super::events::Reporter;
use super::margins::{margin_dots, margins, with_margin_lines};
use super::media::{Inserted, inserted_tape};
use super::plan::{PrintPlan, lost_line};
use crate::global::Switch;
use crate::output::{Ports, Rendered, UseCaseError, images, render};
use crate::preview::{self, LabelLengths, Pieces, Usage};
use crate::request::{Action, LabelRequest};

/// The labels of a request for one printer.
pub(super) struct PrinterLabels<'a> {
    pub(super) request: &'a LabelRequest,
    pub(super) inserted: Inserted<'a>,
    pub(super) rendered: Rendered,
    /// Their lengths and the strips of copies.
    pub(super) lengths: LabelLengths,
    /// `--margin` as sent to the printer.
    pub(super) margin: Option<u16>,
    pub(super) plan: PrintPlan,
}

impl<'a> PrinterLabels<'a> {
    /// Renders the labels and decides about margins and cuts; `None` if there is nothing to
    /// render.
    ///
    /// # Errors
    /// The errors of rendering; for printing [`PrinterError::TooLong`] (FR-PRN-06).
    pub(super) fn new(
        request: &'a LabelRequest,
        inserted: Inserted<'a>,
        ports: &mut Ports<'_>,
        reporter: &mut dyn Reporter,
    ) -> Result<Option<Self>, UseCaseError> {
        let (device, settings) = (inserted.device, &request.settings);
        let mut lengths = inserted.surface.lengths;
        let resolution = lengths.resolution;
        let rendered = render(request, &inserted.surface, ports, reporter)?;
        if rendered.labels.is_empty() {
            return Ok(None);
        }
        let labels: Vec<Bitmap> = with_margin_lines(
            images(&rendered.labels),
            settings.margin,
            device,
            resolution.along,
        );
        // FR-PRN-06: before the preview and before anything is sent.
        if matches!(request.action, Action::Print(_))
            && let Some(label) = lengths.of(request, &labels).too_long().next()
        {
            let index = label.number.map_or(0, |number| number - 1);
            return Err(rendered.located(request, index, None, PrinterError::TooLong(label)));
        }
        let margin = margin_dots(settings.margin, device, resolution, reporter);
        let plan = PrintPlan::new(request, device, &labels, margin, lengths.maximum.dots);
        lengths.strips = plan.copies.several().then_some(plan.copies);
        Ok(Some(Self {
            request,
            lengths: lengths.of(request, &labels),
            inserted,
            rendered,
            margin,
            plan,
        }))
    }

    /// The preview of the labels as this printer prints and cuts them.
    pub(super) fn preview(&self) -> TapePreview {
        let Self {
            request,
            inserted: Inserted { device, surface },
            rendered,
            plan,
            ..
        } = self;
        let (settings, resolution) = (&request.settings, surface.lengths.resolution);
        let labels: Vec<Label> = rendered
            .labels
            .iter()
            .map(|label| Label {
                image: label.image.without_overlap(surface.across.overlap),
                margins: label.margins.clone(),
                contents: label.contents.clone(),
                font_sizes: label.font_sizes.clone(),
            })
            .collect();
        let along = resolution.along;
        let auto_cut = plan.has_auto_cut();
        let dots =
            |cmm: Option<u16>| cmm.map_or(0, |cmm| Length::CentiMm(u32::from(cmm)).to_px(along));
        let blank = dots(device.blank_start_cmm);
        let loses_line = auto_cut && device.flags.contains(DeviceFlags::LOSES_LINE_AT_CUT);
        let (at, count) = lost_line(resolution);
        let pieces = Pieces {
            margins: Some(margins(device, settings.margin, along)),
            blank_start: if auto_cut { 0 } else { blank },
            minimum: dots(device.min_tape_cmm),
            copies: plan.copies.size,
            auto_cut: Some(auto_cut),
            open_end: settings.switches.is_on(Switch::Chain) && !request.cut_after,
            usage: Some(Usage {
                strips: plan.copies,
                blank,
                blanks: plan.jobs(),
            }),
            lost: loses_line.then_some(LostLine { at, count }),
            compensated: settings.switches.is_on(Switch::CompensateCut),
            shown: rendered.shown(request),
        };
        let print_width = surface.across.print_width;
        preview::image(&labels, print_width, &surface.tape, pieces, resolution)
    }
}

/// The preview without output for `--tape-width` (FR-PRV-01, Q-190): the labels as `device` would
/// print them.
pub(super) fn show_inserted(
    request: &LabelRequest,
    device: &DeviceInfo,
    tape: &'static TapeInfo,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<(), UseCaseError> {
    let inserted = inserted_tape(request, device, tape, reporter);
    match PrinterLabels::new(request, inserted, ports, reporter)? {
        Some(labels) => preview::show(&labels.preview(), &labels.lengths, ports),
        None => Ok(()),
    }
}
