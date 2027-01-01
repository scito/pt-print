// SPDX-License-Identifier: GPL-3.0-only
//! The pages of a print job and where the tape is cut (FR-OUT-03, FR-OUT-05, FR-CUT), decided
//! before anything is sent. The preview and the print job use the same plan.

use pt_print_protocol::device::DeviceFlags;
use pt_print_protocol::session::DEFAULT_MARGIN_DOTS;
use pt_print_protocol::{AutoCut, DeviceInfo, PageSettings, RasterImage};
use pt_print_render::{Bitmap, Resolution, join};

use super::events::DoneLabel;
use super::models::supports;
use crate::OptionId;
use crate::global::Switch;
use crate::preview::Strips;
use crate::records::RecordPlace;
use crate::request::LabelRequest;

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

/// What is printed in which order, and where the tape is cut.
pub(super) struct PrintPlan {
    /// The copies and strips as given.
    pub(super) copies: Strips,
    images: PageImages,
    separation: Separation,
    /// A cut of its own before the pages, as the standalone `-C` (FR-OUT-05).
    pub(super) cut_first: bool,
    auto_cut: AutoCut,
    /// No cut after the last page (FR-PRN-04).
    chain: bool,
    reports: Reports,
}

/// When the printer reports a page as printed, which decides where the program waits (FR-STS-02).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reports {
    /// A reference model: the program waits after every page (E22), and the last one ends the job
    /// with `--chain` too (E20).
    Reference,
    /// A model without reference profile: the program waits over Bluetooth.
    ByItself,
    /// No status by itself, so a wait for it can time out (flag `SI`).
    Silent,
}

/// What the pages show.
enum PageImages {
    /// A label each; the whole sequence once per copy (FR-CUT).
    Labels(Vec<RasterImage>),
    /// A strip of copies of the only label each (Q-149), the last one may be shorter.
    Strips {
        full: RasterImage,
        rest: Option<RasterImage>,
    },
}

impl PageImages {
    /// Number of pages for `copies`.
    fn pages(&self, copies: Strips) -> u32 {
        match self {
            Self::Labels(labels) => {
                let labels = u32::try_from(labels.len()).unwrap_or(u32::MAX);
                copies.copies.saturating_mul(labels)
            }
            Self::Strips { .. } => strips_in(copies),
        }
    }
}

/// How the tape is cut after a page that is not the last one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Separation {
    /// The printer cuts by itself, within the job (Q-60, Q-92, `ESC i A`).
    AutoCut,
    /// The page ends with `1A`, the next one starts a new job (Q-121 (a)).
    NewJob,
    /// The page ends with `1A`, the job goes on (Q-123 (1)).
    Eject,
}

/// A page of the job.
#[allow(clippy::struct_excessive_bools)] // independent properties of a page
pub(super) struct PlannedPage<'a> {
    /// Number of the page, from 0.
    index: u32,
    pub(super) image: &'a RasterImage,
    /// Index of the label.
    pub(super) label: usize,
    /// Number of the copy, from 1, and how many there are, if there are several and each is a
    /// page.
    pub(super) copy: Option<(u32, u32)>,
    /// Starts a further job in the same session.
    pub(super) starts_job: bool,
    /// The job goes on after it, or `--chain` on models without reference: it ends with `0C`
    /// instead of `1A` (FR-PRN-04).
    pub(super) continued: bool,
    /// Whether the program waits until it is printed.
    pub(super) wait: bool,
    /// `--chain` for its job: the printer neither feeds nor cuts at the end (FR-PRN-02 step 8).
    pub(super) chain: bool,
}

impl PlannedPage<'_> {
    /// Whether it is the first page of its job (`ESC i z` n9).
    pub(super) fn is_first(&self) -> bool {
        self.index == 0 || self.starts_job
    }
}

impl PrintPlan {
    /// One page per label and copy; on reference models a strip of several copies is one page
    /// (Q-149), unless it would be longer than `maximum` (FR-PRN-06). `margin` is `--margin` as
    /// sent with `ESC i d`.
    pub(super) fn new(
        request: &LabelRequest,
        device: &DeviceInfo,
        labels: &[Bitmap],
        margin: Option<u16>,
        maximum: u32,
    ) -> Self {
        let settings = &request.settings;
        let reference = device.profile.is_reference();
        let number = u32::try_from(labels.len()).unwrap_or(u32::MAX);
        let copies = Strips::new(settings.copies, settings.cut_every, number);
        let strips = match labels {
            [label] if reference && copies.several() => {
                let gap = 2 * u32::from(margin.unwrap_or(DEFAULT_MARGIN_DOTS));
                strip_images(label, copies, gap, maximum)
            }
            _ => None,
        };
        // strips of several copies whose copies are pages of their own
        let long_strips = copies.several() && strips.is_none();
        let cut_each = (!reference
            && device.flags.contains(DeviceFlags::CUT_EACH)
            && copies.size < copies.copies)
            .then(|| u8::try_from(copies.size).unwrap_or(u8::MAX));
        let separation = match reference {
            true if long_strips => Separation::NewJob,
            true => Separation::AutoCut,
            false if cut_each.is_some() => Separation::AutoCut,
            false => Separation::Eject,
        };
        let images = strips.unwrap_or_else(|| {
            PageImages::Labels(labels.iter().map(super::raster_image).collect())
        });
        // --auto-cut, or -C before the first label (Q-92)
        let cut_at_start = (settings.switches.is_on(Switch::AutoCut) || request.cut_before)
            && supports(device, OptionId::AutoCut);
        // auto cut would cut these strips after every copy (Q-123 (2))
        let cut_first = cut_at_start && long_strips && cut_each.is_none();
        // several pages of reference models have it without --auto-cut too (Q-60, Q-92)
        let between = separation == Separation::AutoCut && images.pages(copies) > 1;
        // -C after the last label cuts even with --chain (Q-92)
        let chain = settings.switches.is_on(Switch::Chain) && !request.cut_after;
        Self {
            copies,
            images,
            separation,
            cut_first,
            auto_cut: match cut_each {
                Some(copies) => AutoCut::EachNth(copies),
                None if between || (cut_at_start && !cut_first) => AutoCut::EveryPage,
                // strips that are jobs of their own must be cut at their end (FR-PRN-03)
                None if reference && chain && !long_strips => AutoCut::Off,
                None => AutoCut::Unset,
            },
            chain,
            reports: if reference {
                Reports::Reference
            } else if device.flags.contains(DeviceFlags::SILENT_BY_DEFAULT) {
                Reports::Silent
            } else {
                Reports::ByItself
            },
        }
    }

    /// `settings` with what the pages have in common.
    pub(super) fn page_settings(&self, settings: PageSettings) -> PageSettings {
        PageSettings {
            auto_cut: self.auto_cut,
            ..settings
        }
    }

    /// Whether the pages have auto cut, which also cuts off the blank tape between cutter and
    /// print head before the first one (E19).
    pub(super) fn has_auto_cut(&self) -> bool {
        matches!(self.auto_cut, AutoCut::EveryPage | AutoCut::EachNth(_))
    }

    /// Jobs that start with the blank tape between cutter and print head: strips printed as jobs
    /// of their own and the cut before them have it each (FR-OUT-05, Q-149).
    pub(super) fn jobs(&self) -> u32 {
        let jobs = match self.separation {
            Separation::NewJob => strips_in(self.copies),
            Separation::AutoCut | Separation::Eject => 1,
        };
        jobs + u32::from(self.cut_first)
    }

    /// `--compensate-cut` (FR-PRN-10): if the pages are sent with auto cut, each gets the raster
    /// line twice that the printer loses when it stops to cut, unless the page ends before that
    /// place or would get longer than `maximum` (FR-PRN-06).
    pub(super) fn compensate(&mut self, resolution: Resolution, margin: Option<u16>, maximum: u32) {
        if !self.has_auto_cut() {
            return;
        }
        let (place, count) = lost_line(resolution);
        // A place in the margin needs no compensation.
        let Some(line) = place.checked_sub(margin.unwrap_or(DEFAULT_MARGIN_DOTS).into()) else {
            return;
        };
        let images: Vec<&mut RasterImage> = match &mut self.images {
            PageImages::Labels(labels) => labels.iter_mut().collect(),
            PageImages::Strips { full, rest } => std::iter::once(full).chain(rest).collect(),
        };
        for image in images {
            let doubled = image.with_lines_doubled(line, count);
            if doubled.length() <= maximum {
                *image = doubled;
            }
        }
    }

    /// Number of pages.
    pub(super) fn total(&self) -> u32 {
        self.images.pages(self.copies)
    }

    /// Whether the program waits for a page, or the cut, before another one. Reference models: on
    /// every transport (E22); the others over `bluetooth`, unless they send no status by themselves:
    /// a timeout would keep the other pages from being printed (Q-265).
    pub(super) fn waits_between(&self, bluetooth: bool) -> bool {
        match self.reports {
            Reports::Reference => true,
            Reports::ByItself => bluetooth,
            Reports::Silent => false,
        }
    }

    /// The pages in their order; there can be up to 4294967295 (`--copies`). Over `bluetooth` the
    /// program also waits after the pages of the other models (FR-STS-02, Q-265).
    pub(super) fn pages(&self, bluetooth: bool) -> impl Iterator<Item = PlannedPage<'_>> {
        (0..self.total()).map(move |index| self.page(index, bluetooth))
    }

    fn page(&self, index: u32, bluetooth: bool) -> PlannedPage<'_> {
        let last = index + 1 == self.total();
        let reference = self.reports == Reports::Reference;
        let (label, copy) = self.label_and_copy(index);
        let image = match &self.images {
            PageImages::Labels(labels) => &labels[label],
            PageImages::Strips { full, rest } => match rest {
                Some(rest) if last => rest,
                _ => full,
            },
        };
        let copies = self.copies.copies;
        let strips = matches!(self.images, PageImages::Strips { .. });
        PlannedPage {
            index,
            image,
            label,
            copy: (copies > 1 && !strips).then_some((copy + 1, copies)),
            starts_job: self.separation == Separation::NewJob
                && match index.checked_sub(1) {
                    Some(before) => self.cut_after(before),
                    // after a cut of its own
                    None => self.cut_first,
                },
            continued: if last {
                self.chain && !reference
            } else {
                self.separation == Separation::AutoCut || !self.cut_after(index)
            },
            wait: if last {
                // with --chain only reference models (Q-118)
                reference || (bluetooth && !self.chain)
            } else {
                self.waits_between(bluetooth)
            },
            chain: self.chain
                && (self.separation != Separation::NewJob || self.in_last_strip(copy)),
        }
    }

    /// Whether the copy `copy` (from 0) belongs to the last strip.
    fn in_last_strip(&self, copy: u32) -> bool {
        copy / self.copies.size == (self.copies.copies - 1) / self.copies.size
    }

    /// Index of the label of a page and its copy, from 0; for a strip its first copy.
    fn label_and_copy(&self, index: u32) -> (usize, u32) {
        match &self.images {
            PageImages::Labels(labels) => {
                let labels = u32::try_from(labels.len()).unwrap_or(u32::MAX);
                ((index % labels) as usize, index / labels)
            }
            PageImages::Strips { .. } => (0, index.saturating_mul(self.copies.size)),
        }
    }

    /// Whether the tape is cut after a page that is not the last one: `-C` cuts between labels,
    /// `--cut-every` between copies (FR-CUT, FR-OUT-05).
    fn cut_after(&self, index: u32) -> bool {
        match &self.images {
            PageImages::Labels(labels) => {
                let (label, copy) = self.label_and_copy(index);
                label + 1 < labels.len() || self.copies.ends_strip(copy)
            }
            PageImages::Strips { .. } => true,
        }
    }

    /// What is done after `page` for `-v` (FR-EXT-19): the copies of its strip (Q-243), its
    /// record if the next label belongs to another one, or the copy after its last label; `None`
    /// for a single label. `place_of` gives the record of a label.
    pub(super) fn done(
        &self,
        page: &PlannedPage<'_>,
        place_of: impl Fn(usize) -> Option<RecordPlace>,
    ) -> Option<DoneLabel> {
        let (_, before) = self.label_and_copy(page.index);
        let of = self.copies.copies;
        let labels = match &self.images {
            PageImages::Labels(labels) => labels.len(),
            PageImages::Strips { .. } => {
                return Some(DoneLabel::Copies {
                    first: before + 1,
                    last: before.saturating_add(self.copies.size).min(of),
                    of,
                });
            }
        };
        let next = Some(page.label + 1).filter(|&next| next < labels);
        if let Some(place) = place_of(page.label) {
            let next = next.and_then(place_of);
            let complete = next.is_none_or(|next| next.number != place.number);
            let copy = page.copy;
            return complete.then_some(DoneLabel::Record(RecordPlace { copy, ..place }));
        }
        page.copy
            .filter(|_| next.is_none())
            .map(|(copy, of)| DoneLabel::Copies {
                first: copy,
                last: copy,
                of,
            })
    }
}

/// Number of strips, with the shorter one at the end.
fn strips_in(copies: Strips) -> u32 {
    let (full, rest) = copies.counts();
    full + u32::from(rest > 0)
}

/// Every strip as one image, with `gap` white raster lines between its copies; `None` if it would
/// be longer than `maximum`.
fn strip_images(label: &Bitmap, copies: Strips, gap: u32, maximum: u32) -> Option<PageImages> {
    let length = u64::from(label.width()) * u64::from(copies.size)
        + u64::from(gap) * u64::from(copies.size - 1);
    if length > u64::from(maximum) {
        return None;
    }
    let strip = |copies: u32| {
        let mut parts = vec![label.clone()];
        for _ in 1..copies {
            parts.push(Bitmap::new(gap, label.height()));
            parts.push(label.clone());
        }
        join(&parts).as_ref().map(super::raster_image)
    };
    let (_, rest) = copies.counts();
    Some(PageImages::Strips {
        full: strip(copies.size)?,
        rest: match rest {
            0 => None,
            rest => Some(strip(rest)?),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arguments, ConfigValues, Platform, resolve};
    use pt_print_protocol::device::find_by_name;

    /// A print job: the model, the lengths of its labels and the options.
    #[derive(Clone, Copy)]
    struct PrintJob {
        model: &'static str,
        labels: &'static [u32],
        copies: u32,
        cut_every: Option<u32>,
        switches: &'static [Switch],
        cut_after: bool,
    }

    const REFERENCE: PrintJob = PrintJob {
        model: "PT-P710BT",
        labels: &[10],
        copies: 1,
        cut_every: None,
        switches: &[],
        cut_after: false,
    };

    /// No `ESC i A`: `1A` cuts.
    const EJECTS: PrintJob = PrintJob {
        model: "PT-P700",
        ..REFERENCE
    };

    /// With `ESC i A`.
    const CUTS_EACH: PrintJob = PrintJob {
        model: "PT-P900",
        ..REFERENCE
    };

    /// `job` with strips of `size` copies.
    fn strips(job: PrintJob, copies: u32, size: u32) -> PrintJob {
        PrintJob {
            copies,
            cut_every: Some(size),
            ..job
        }
    }

    impl PrintJob {
        fn device(self) -> &'static DeviceInfo {
            find_by_name(self.model).unwrap()
        }

        /// Pages longer than 100 dots are too long.
        fn plan(self) -> PrintPlan {
            let mut arguments = Arguments {
                platform: Platform::Linux,
                ..Arguments::default()
            };
            arguments.global.copies = Some(self.copies);
            arguments.global.cut_every = self.cut_every;
            for switch in self.switches {
                arguments.global.switches.set(*switch, true);
            }
            let mut request = resolve(&arguments, &ConfigValues::default()).unwrap();
            request.cut_after = self.cut_after;
            let labels: Vec<Bitmap> = self.labels.iter().map(|&px| Bitmap::new(px, 76)).collect();
            PrintPlan::new(&request, self.device(), &labels, None, 100)
        }

        /// The pages: `cut` for the cut of its own, `@` before a further job, `1:` for the first
        /// page of a job, the length, `+` if the job goes on, `w` if the program waits.
        fn pages(self, bluetooth: bool) -> String {
            let plan = self.plan();
            let mut parts: Vec<String> = Vec::new();
            if plan.cut_first {
                parts.push("cut".to_owned());
            }
            parts.extend(plan.pages(bluetooth).map(|page| {
                let mark = |given: bool, mark: &'static str| if given { mark } else { "" };
                format!(
                    "{}{}{}{}{}",
                    mark(page.starts_job, "@"),
                    mark(page.is_first(), "1:"),
                    page.image.length(),
                    mark(page.continued, "+"),
                    mark(page.wait, "w")
                )
            }));
            parts.join(" ")
        }
    }

    #[test]
    fn fr_out_03_pages_of_labels_and_copies() {
        let labels = |job| PrintJob {
            labels: &[10, 20],
            ..job
        };
        let both = |job| PrintJob { copies: 2, ..job };
        // reference models cut by themselves and wait after every page (Q-60, Q-92, E22)
        assert_eq!(REFERENCE.pages(false), "1:10w");
        assert_eq!(labels(REFERENCE).pages(false), "1:10+w 20w");
        assert_eq!(both(REFERENCE).pages(false), "1:10+w 10w");
        let all = both(labels(REFERENCE));
        assert_eq!(all.pages(false), "1:10+w 20+w 10+w 20w");
        assert_eq!(all.pages(true), all.pages(false));
        // the others end a label with 1A (FR-CUT, Q-123 (1)), or cut copies with ESC i A
        assert_eq!(both(labels(EJECTS)).pages(false), "1:10 20 10 20");
        assert_eq!(labels(CUTS_EACH).pages(false), "1:10 20");
        assert_eq!(both(labels(CUTS_EACH)).pages(false), "1:10+ 20+ 10+ 20");
        // over Bluetooth they wait after every page too (FR-STS-02, Q-265)
        assert_eq!(both(EJECTS).pages(true), "1:10w 10w");
        assert_eq!(both(CUTS_EACH).pages(true), "1:10+w 10w");
    }

    /// Q-265: a timeout after the first page would keep the others from being printed.
    #[test]
    fn fr_sts_02_silent_models_are_waited_for_only_at_the_end() {
        for model in ["PT-P910BT", "PT-E310BT", "PT-E560BT"] {
            let job = PrintJob {
                model,
                labels: &[10, 20],
                ..REFERENCE
            };
            assert_eq!(job.pages(true), "1:10 20w", "{model}");
            assert!(!job.plan().waits_between(true));
        }
        assert!(EJECTS.plan().waits_between(true));
        assert!(!EJECTS.plan().waits_between(false));
    }

    #[test]
    fn fr_out_05_pages_of_strips() {
        // Q-149: one page per strip, 28 dots between two copies
        assert_eq!(strips(REFERENCE, 5, 2).pages(false), "1:48+w 48+w 10w");
        assert_eq!(strips(REFERENCE, 4, 2).pages(false), "1:48+w 48w");
        assert_eq!(strips(REFERENCE, 2, 0).pages(false), "1:48w");
        // Q-121 (a): too long for one page, so one job per strip
        assert_eq!(
            strips(REFERENCE, 5, 4).pages(false),
            "1:10+w 10+w 10+w 10w @1:10w"
        );
        assert_eq!(strips(EJECTS, 5, 2).pages(false), "1:10+ 10 10+ 10 10");
        assert_eq!(strips(CUTS_EACH, 3, 2).pages(false), "1:10+ 10+ 10");
        assert_eq!(strips(CUTS_EACH, 3, 0).pages(false), "1:10+ 10+ 10");
        // -C decides alone (Q-123 (3))
        let labels = PrintJob {
            labels: &[10, 20],
            ..strips(EJECTS, 2, 0)
        };
        assert_eq!(labels.pages(false), "1:10 20 10 20");
    }

    #[test]
    fn q_123_cut_before_the_strips() {
        let auto_cut = |job| PrintJob {
            switches: &[Switch::AutoCut],
            ..job
        };
        // a cut of its own, then a new job on reference models
        assert_eq!(
            auto_cut(strips(REFERENCE, 4, 0)).pages(false),
            "cut @1:10+w 10+w 10+w 10w"
        );
        assert_eq!(auto_cut(strips(EJECTS, 2, 0)).pages(true), "cut 1:10+w 10w");
        // not in strips that are one page, with ESC i A (none if no copy is cut), for single
        // copies, without flag PC
        for (job, pages) in [
            (strips(REFERENCE, 2, 0), "1:48w"),
            (strips(CUTS_EACH, 3, 2), "1:10+ 10+ 10"),
            (strips(CUTS_EACH, 3, 0), "cut 1:10+ 10+ 10"),
            (strips(EJECTS, 2, 1), "1:10 10"),
            (
                PrintJob {
                    model: "PT-2730",
                    ..strips(EJECTS, 2, 0)
                },
                "1:10+ 10",
            ),
        ] {
            assert_eq!(auto_cut(job).pages(false), pages, "{}", job.model);
        }
    }

    #[test]
    fn fr_prn_04_last_page_with_chain() {
        let chain = |job| PrintJob {
            switches: &[Switch::Chain],
            ..job
        };
        // reference models end the job, ESC i K 00 keeps them from cutting (Q-255)
        assert_eq!(chain(REFERENCE).pages(false), "1:10w");
        assert_eq!(chain(strips(REFERENCE, 2, 1)).pages(false), "1:10+w 10w");
        assert_eq!(chain(strips(EJECTS, 2, 1)).pages(false), "1:10 10+");
        // Q-118: only reference models wait after the last page then
        assert_eq!(chain(strips(EJECTS, 2, 1)).pages(true), "1:10w 10+");
        // -C after the last label cuts it (Q-92)
        let cut = |job| PrintJob {
            cut_after: true,
            ..chain(job)
        };
        assert_eq!(cut(REFERENCE).pages(false), "1:10w");
        assert_eq!(cut(strips(EJECTS, 2, 1)).pages(true), "1:10w 10w");
        assert!(!cut(EJECTS).plan().pages(false).any(|page| page.chain));
        // strips that are jobs of their own are cut, except the last one (Q-255)
        let chained = |job: PrintJob| -> Vec<bool> {
            chain(job)
                .plan()
                .pages(false)
                .map(|page| page.chain)
                .collect()
        };
        assert_eq!(
            chained(strips(REFERENCE, 6, 4)),
            [false, false, false, false, true, true]
        );
        assert_eq!(chained(strips(REFERENCE, 5, 2)), [true; 3]);
        assert_eq!(chained(strips(EJECTS, 3, 1)), [true; 3]);
    }

    /// FR-PRV-01: the blank tape in the preview counts the jobs that are sent.
    #[test]
    fn fr_prv_01_jobs_are_those_of_the_pages() {
        for switches in [&[][..], &[Switch::AutoCut]] {
            for copies in 1..=9 {
                for size in 0..=9 {
                    let job = PrintJob {
                        switches,
                        ..strips(REFERENCE, copies, size)
                    };
                    let first = job
                        .plan()
                        .pages(false)
                        .filter(PlannedPage::is_first)
                        .count();
                    let jobs = first + usize::from(job.plan().cut_first);
                    let counted = job.plan().jobs();
                    assert_eq!(usize::try_from(counted), Ok(jobs), "{copies} {size}");
                }
            }
        }
    }

    /// The pages are no list: `--copies` has no other limit (FR-CLI-02).
    #[test]
    fn fr_out_03_the_largest_number_of_copies() {
        for (job, total) in [
            (strips(REFERENCE, u32::MAX, 1), u32::MAX),
            (strips(REFERENCE, u32::MAX, 2), u32::MAX / 2 + 1),
            (strips(REFERENCE, u32::MAX, 0), u32::MAX),
            (strips(EJECTS, u32::MAX, 0), u32::MAX),
        ] {
            let plan = job.plan();
            assert_eq!(plan.total(), total);
            let page = plan.page(total - 1, false);
            assert!(!page.continued);
            let last = u32::MAX;
            let done = plan.done(&page, |_| None);
            assert!(
                matches!(done, Some(DoneLabel::Copies { last: copy, of, .. }) if copy == last && of == last),
                "{done:?}"
            );
        }
    }

    /// FR-PRN-03, FR-OUT-05, Q-60: which models get `ESC i M` and `ESC i A` for several copies,
    /// for several labels and for `--auto-cut`; the preview says the same (FR-PRV-01).
    #[test]
    fn fr_prn_03_auto_cut_per_model() {
        use AutoCut::{EachNth, EveryPage, Off, Unset};
        for (model, copies, labels, given) in [
            // the reference profile: in every page of several
            ("PT-P710BT", EveryPage, EveryPage, EveryPage),
            // no flag PC, so not with --auto-cut
            ("PT-P750W", EveryPage, EveryPage, Unset),
            // ESC i A between copies
            ("PT-P900", EachNth(1), Unset, EveryPage),
            ("PT-E560BT", EachNth(1), Unset, Unset),
            // 1A after every label
            ("PT-P700", Unset, Unset, EveryPage),
            ("PT-2700", Unset, Unset, EveryPage),
            ("PT-2420PC", Unset, Unset, Unset),
        ] {
            let one = PrintJob { model, ..REFERENCE };
            let auto_cut = |job: PrintJob| {
                let plan = job.plan();
                let sent = plan.page_settings(PageSettings::default()).auto_cut;
                assert_eq!(plan.has_auto_cut(), !matches!(sent, Off | Unset), "{model}");
                sent
            };
            assert_eq!(auto_cut(one), Unset, "{model}");
            // Q-255 (1): off with --chain on reference models, not with a cut at the end
            let chain = |job| PrintJob {
                switches: &[Switch::Chain],
                ..job
            };
            let reference = one.device().profile.is_reference();
            let off = if reference { Off } else { Unset };
            assert_eq!(auto_cut(chain(one)), off, "{model}");
            let cut_after = true;
            let cut = PrintJob { cut_after, ..one };
            assert_eq!(auto_cut(chain(cut)), Unset, "{model}");
            assert_eq!(auto_cut(strips(one, 2, 1)), copies, "{model}");
            let two = PrintJob {
                labels: &[10, 10],
                ..one
            };
            assert_eq!(auto_cut(two), labels, "{model}");
            let switch = PrintJob {
                switches: &[Switch::AutoCut],
                ..one
            };
            assert_eq!(auto_cut(switch), given, "{model}");
        }
        // too long for one page: each strip must be cut at its end
        let chained = PrintJob {
            switches: &[Switch::Chain],
            ..strips(REFERENCE, 8, 4)
        };
        assert_eq!(chained.plan().auto_cut, Unset);
        let each = strips(CUTS_EACH, 9, 4).plan();
        assert_eq!(each.auto_cut, EachNth(4));
        // strips that auto cut would cut after every copy have none
        for job in [strips(REFERENCE, 4, 0), strips(EJECTS, 2, 0)] {
            let switches = &[Switch::AutoCut];
            assert!(!PrintJob { switches, ..job }.plan().has_auto_cut());
        }
    }
}
