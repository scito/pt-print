// SPDX-License-Identifier: GPL-3.0-only
//! The pages of a print job and where the tape is cut (FR-OUT-03, FR-OUT-05, FR-CUT).

use pt_print_protocol::device::DeviceFlags;
use pt_print_protocol::{DeviceInfo, Page, PageSettings, PrintError, RasterImage, raster};
use pt_print_render::{Bitmap, Resolution, join};

use super::Outcome;
use super::error::PrinterError;
use super::events::{DoneLabel, Event, Reporter, Session, flush};
use super::margins::DEFAULT_MARGIN_DOTS;
use super::models::supports;
use super::show::PrinterLabels;
use crate::OptionId;
use crate::global::Switch;
use crate::output::UseCaseError;
use crate::preview::Strips;
use crate::records::RecordPlace;
use crate::request::{LabelRequest, Settings};

/// Where the `LC` models lose a raster line with auto cut, in dots after the cut, and how many
/// lines to send twice for it: at the printer dpi and with high resolution (measured on the
/// PT-P710BT, 180 dpi; FR-PRN-10, Q-150, device tests Z1-Z12).
pub(super) fn lost_line(resolution: Resolution) -> (u32, u32) {
    if resolution.stretch() > 1 {
        (320, 2)
    } else {
        (161, 1)
    }
}

/// Where the tape is cut (FR-OUT-05, FR-CUT).
pub(super) struct Cutting {
    /// The copies and strips as given.
    pub(super) copies: Strips,
    pub(super) job: JobPages,
    /// Models with `ESC i A` cut between copies with it.
    pub(super) cut_each: Option<u8>,
    /// Auto cut in the first page.
    pub(super) precut: bool,
    /// A cut of its own before the first page.
    pub(super) cut_first: bool,
}

impl Cutting {
    pub(super) fn new(
        request: &LabelRequest,
        device: &DeviceInfo,
        labels: &[Bitmap],
        margin: Option<u16>,
        maximum: u32,
    ) -> Self {
        let settings = &request.settings;
        let reference = device.profile.is_reference();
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
    pub(super) fn jobs(&self) -> u32 {
        let (full, rest) = self.job.strips.counts();
        let strips = if self.job.strips.several() {
            full + u32::from(rest > 0)
        } else {
            1
        };
        strips + u32::from(self.cut_first)
    }

    /// `--compensate-cut` (FR-PRN-10): if the pages are sent with auto cut, each gets the raster
    /// line twice that the printer loses when it stops to cut, unless the page ends before that
    /// place or would get longer than `maximum` (FR-PRN-06).
    pub(super) fn compensate(&mut self, resolution: Resolution, margin: Option<u16>, maximum: u32) {
        if !(self.precut || self.job.auto_cut()) {
            return;
        }
        let (place, count) = lost_line(resolution);
        // A place in the margin needs no compensation.
        let Some(line) = place.checked_sub(margin.map_or(DEFAULT_MARGIN_DOTS, u32::from)) else {
            return;
        };
        for image in &mut self.job.images {
            let doubled = image.with_lines_doubled(line, count);
            if doubled.length() <= maximum {
                *image = doubled;
            }
        }
    }

    /// Whether the first page of `device` has auto cut, which cuts off the blank tape between
    /// cutter and print head (E19). Without the reference profile several pages have none, their
    /// `1A` cuts (FR-OUT-05).
    pub(super) fn cuts_at_the_start(&self, device: &DeviceInfo) -> bool {
        (device.profile.is_reference() && self.job.auto_cut())
            || self.cut_each.is_some()
            || (self.precut && supports(device, OptionId::AutoCut))
    }
}

/// The images of a job and how often they are printed (FR-OUT-03, FR-OUT-05).
pub(super) struct JobPages {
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

    /// Number of pages of the job.
    fn total(&self) -> u32 {
        self.copies
            .saturating_mul(u32::try_from(self.order.len()).unwrap_or(u32::MAX))
    }

    /// Auto cut in every page (Q-60, Q-92), also without `--auto-cut`.
    pub(super) fn auto_cut(&self) -> bool {
        self.total() > 1 && !self.strips.several()
    }
}

/// Prints the labels (FR-PRN, FR-OUT-03): the cut before them, then every copy of every section,
/// cut as `-C` and `--cut-every` say (FR-CUT, FR-OUT-05). `settings` say how the pages are sent.
pub(super) fn print_pages(
    session: &mut Session<'_>,
    labels: &PrinterLabels<'_>,
    settings: PageSettings,
    bluetooth: bool,
    reporter: &mut dyn Reporter,
) -> Result<Outcome, UseCaseError> {
    let PrinterLabels {
        request,
        rendered,
        cutting,
        ..
    } = labels;
    let Cutting { job, cut_each, .. } = cutting;
    let reference = session.device().profile.is_reference();
    let chain = request.settings.switches.is_on(Switch::Chain);
    if cutting.cut_first {
        // FR-OUT-05, Q-123 (2): a cut of its own as the standalone -C, then the strips.
        cut(
            session,
            PageSettings { chain, ..settings },
            bluetooth,
            reporter,
        )?;
    }
    let settings = PageSettings {
        // -C after the last section cuts even with --chain (Q-92).
        chain: chain && !request.cut_after,
        precut: cutting.precut,
        auto_cut: job.auto_cut(),
        cut_each: *cut_each,
        margin_dots: labels.margin,
        ..settings
    };
    let strips = job.strips;
    let sections = u32::try_from(job.order.len()).unwrap_or(u32::MAX);
    let total = job.total();
    // after a cut of its own the first page starts a new job
    let mut new_job = reference && cutting.cut_first;
    for (index, &page) in (0..total).zip(job.order.iter().cycle()) {
        let last = index + 1 == total;
        let (copy, section) = (index / sections, index % sections);
        // -C cuts between sections, --cut-every between copies (FR-CUT, FR-OUT-05).
        let cut_after = !last && (section + 1 < sections || strips.ends_strip(copy));
        let continued = if last {
            settings.chain
        } else if reference {
            // Strips of one copy: auto cut in every page (Q-60, Q-92); longer strips: one job
            // per strip, ended with 1A (Q-121 (a)).
            !strips.several() || !cut_after
        } else {
            // ESC i A cuts by itself; otherwise 1A ends a strip (FR-CUT).
            cut_each.is_some() || !cut_after
        };
        let several = (job.copies > 1).then_some((copy + 1, job.copies));
        // FR-EXT-08: an error names the record
        let located =
            |error: PrinterError| rendered.located(request, section as usize, several, error);
        if new_job {
            let next = session.next_job().map_err(PrinterError::Print);
            next.map_err(located)?;
        }
        let page = Page {
            image: &job.images[page],
            first: index == 0 || new_job,
            continued,
            settings,
        };
        // Reference models wait after every page, with --chain after the last one too (E22,
        // Q-118); over Bluetooth the others wait after the last one, except with --chain
        // (FR-STS-02).
        let wait = reference || (bluetooth && last && !settings.chain);
        print_page(session, &page, wait, reporter).map_err(located)?;
        let place = |section: u32| rendered.place(request, section as usize);
        let done = || {
            job.joined
                .map(|strips| done_strip(strips, index))
                .or_else(|| done_label(&place, section, sections, several))
        };
        if let Some(label) = request.settings.verbose.then(done).flatten() {
            reporter.report(Event::LabelDone {
                label,
                printed: wait,
            });
        }
        new_job = reference && strips.several() && cut_after;
    }
    Ok(Outcome::Printed { pages: total })
}

/// Cuts at once (FR-CUT): one white raster line of the print width, then 1A (E26).
pub(super) fn cut(
    session: &mut Session<'_>,
    settings: PageSettings,
    bluetooth: bool,
    reporter: &mut dyn Reporter,
) -> Result<(), PrinterError> {
    let page = Page {
        image: &RasterImage::blank(1, settings.tape_px),
        first: true,
        continued: false,
        // A cut of its own is a full cut (FR-PRN-09).
        settings: PageSettings {
            half_cut: false,
            ..settings
        },
    };
    // Bluetooth always waits for the end of printing (FR-STS-02).
    let wait = session.device().profile.is_reference() || bluetooth;
    print_page(session, &page, wait, reporter).map_err(|error| match error {
        PrinterError::Print(inner) | PrinterError::TooLarge(inner) => PrinterError::Cut(inner),
        other => other,
    })
}

fn print_page(
    session: &mut Session<'_>,
    page: &Page<'_>,
    wait: bool,
    reporter: &mut dyn Reporter,
) -> Result<(), PrinterError> {
    let device = *session.device();
    if page.image.height() <= page.settings.tape_px {
        reporter.report(Event::ImageSize {
            length: page.image.length(),
            height: page.image.height(),
        });
        if session.observer().enabled {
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
    flush(session, reporter);
    result.map_err(|error| match error {
        PrintError::ImageTooLarge { .. } => PrinterError::TooLarge(error),
        other => PrinterError::Print(other),
    })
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
    let precut = settings.switches.is_on(Switch::AutoCut) || request.cut_before;
    if precut && strips.several() && cut_each.is_none() && supports(device, OptionId::AutoCut) {
        return (false, true);
    }
    (precut, false)
}

/// Adapter render image → protocol raster image (NFR-12).
pub fn raster_image(label: &Bitmap) -> RasterImage {
    RasterImage::from_fn(label.width(), label.height(), |x, y| label.get(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arguments, ConfigValues, Platform, resolve};
    use pt_print_protocol::device::find_by_name;

    /// What `change` asks for, for a printer.
    fn request(change: impl FnOnce(&mut Arguments)) -> LabelRequest {
        let mut arguments = Arguments {
            platform: Platform::Linux,
            ..Arguments::default()
        };
        change(&mut arguments);
        resolve(&arguments, &ConfigValues::default()).unwrap()
    }

    /// FR-PRV-01, FR-OUT-05 (E15): `auto cut` only if `ESC i M` is sent.
    #[test]
    fn fr_prv_01_auto_cut_only_where_it_is_sent() {
        let cuts = |model: &str, labels: usize, copies: u32, precut: bool| {
            let request = request(|arguments| {
                arguments.global.copies = Some(copies);
                if precut {
                    arguments.global.switches.set(Switch::AutoCut, true);
                }
            });
            let device = find_by_name(model).unwrap();
            let labels = vec![Bitmap::new(10, 76); labels];
            Cutting::new(&request, device, &labels, None, 1000).cuts_at_the_start(device)
        };
        for (model, copies, sections, precut) in [
            // the reference profile: ESC i M in every page of several
            ("PT-P710BT", true, true, true),
            // no flag PC, so not with --auto-cut
            ("PT-P750W", true, true, false),
            // ESC i A between copies
            ("PT-P900", true, false, true),
            // 1A after every label
            ("PT-P700", false, false, true),
            ("PT-2730", false, false, false),
        ] {
            assert!(!cuts(model, 1, 1, false), "{model}");
            assert_eq!(cuts(model, 1, 2, false), copies, "{model}");
            assert_eq!(cuts(model, 2, 1, false), sections, "{model}");
            assert_eq!(cuts(model, 1, 1, true), precut, "{model}");
        }
    }
}
