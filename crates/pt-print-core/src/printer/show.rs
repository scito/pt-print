// SPDX-License-Identifier: GPL-3.0-only
//! The preview of labels as a printer prints and cuts them (FR-PRV-01).

use pt_print_protocol::device::DeviceFlags;
use pt_print_protocol::session::Profile;
use pt_print_protocol::{DeviceInfo, TapeInfo, tape};
use pt_print_render::{Label, Length, LostLine, Resolution, TapePreview};

use super::events::{Reporter, forward};
use super::margins::{margin_dots, margins, minimum_label, with_margin_lines};
use super::media::{Media, inserted_tape};
use super::pages::{Cutting, LOST_LINE, LOST_LINES_HIGH_RESOLUTION};
use crate::output::{Across, Ports, UseCaseError, images, render};
use crate::preview;
use crate::preview::{Pieces, Tape, Usage};
use crate::request::LabelRequest;

/// What the preview needs to know about the printer (FR-PRV-01).
pub(super) struct Shown<'a> {
    pub(super) device: &'a DeviceInfo,
    pub(super) media: Media,
    pub(super) across: Across,
    pub(super) resolution: Resolution,
}

impl Shown<'_> {
    /// The preview of `labels` as this printer prints and cuts them.
    pub(super) fn image(
        &self,
        request: &LabelRequest,
        labels: &[Label],
        cutting: &Cutting,
    ) -> TapePreview {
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

    pub(super) fn tape(&self) -> Tape {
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
pub(super) fn show_inserted(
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
