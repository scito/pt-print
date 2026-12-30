// SPDX-License-Identifier: GPL-3.0-only
//! The pages of a print job and where the tape is cut (FR-OUT-03, FR-OUT-05, FR-CUT).

use std::cell::RefCell;

use pt_print_protocol::device::DeviceFlags;
use pt_print_protocol::session::{Page, PrintError, Profile, Session};
use pt_print_protocol::{DeviceInfo, RasterImage, raster};
use pt_print_render::{Bitmap, join};

use super::Outcome;
use super::error::PrinterError;
use super::events::{DoneLabel, Event, Reporter, flush};
use super::margins::DEFAULT_MARGIN_DOTS;
use crate::output::UseCaseError;
use crate::preview::Strips;
use crate::records::RecordPlace;
use crate::request::{LabelRequest, Settings};

/// Where the `LC` models lose a raster line with auto cut, in dots after the cut, and how many
/// lines to send twice for it: at the printer dpi and with high resolution (measured on the
/// PT-P710BT, 180 dpi; FR-PRN-10, Q-150, device tests Z1-Z12).
pub(super) const LOST_LINE: (u32, u32) = (161, 1);
pub(super) const LOST_LINES_HIGH_RESOLUTION: (u32, u32) = (320, 2);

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
    pub(super) fn jobs(&self) -> u32 {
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
    pub(super) fn cuts_at_the_start(&self, device: &DeviceInfo) -> bool {
        self.job.auto_cut()
            || self.cut_each.is_some()
            || (self.precut && device.flags.contains(DeviceFlags::HAS_PRECUT))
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
pub(super) struct Plan<'p> {
    pub(super) pages: &'p PageInput,
    pub(super) job: &'p JobPages,
    pub(super) margin: Option<u16>,
    pub(super) cut_each: Option<u8>,
    pub(super) precut: bool,
    /// The first page starts a new job (after the cut of `cut_first`, reference models).
    pub(super) new_job: bool,
    pub(super) chain: bool,
    pub(super) reference: bool,
    pub(super) bluetooth: bool,
}

/// Sends every copy of every section (FR-OUT-03), cut as `-C` and `--cut-every` say (FR-CUT,
/// FR-OUT-05). `located` adds the record to an error, from its section and copy (FR-EXT-08).
pub(super) fn print_pages(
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
pub(super) fn cut(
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
pub(super) struct PageInput {
    pub(super) tape_px: u32,
    pub(super) media_type: u8,
    pub(super) width_mm: u8,
    pub(super) high_resolution: bool,
    pub(super) compress: bool,
    pub(super) half_cut: bool,
    pub(super) compensate_cut: bool,
}

impl PageInput {
    /// `--compress`, `--halfcut` and `--compensate-cut` where the device has them, with their
    /// warnings (FR-PRN-08, FR-PRN-09, FR-PRN-10).
    pub(super) fn switches(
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
    pub(super) fn compensated(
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

/// Adapter render image → protocol raster image (NFR-12).
pub fn raster_image(label: &Bitmap) -> RasterImage {
    RasterImage::from_fn(label.width(), label.height(), |x, y| label.get(x, y))
}
