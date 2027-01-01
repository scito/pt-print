// SPDX-License-Identifier: GPL-3.0-only
//! Sending the pages of a print job (FR-PRN, FR-OUT-03) and the cut of its own (FR-CUT).

use pt_print_protocol::{Page, PageSettings, PrintError, RasterImage, raster};
use pt_print_render::Bitmap;

use super::Outcome;
use super::error::PrinterError;
use super::events::{Event, Reporter, Session, flush};
use super::show::PrinterLabels;
use crate::output::UseCaseError;

/// Prints the labels (FR-PRN, FR-OUT-03): the cut before them, then the pages of the plan (FR-CUT,
/// FR-OUT-05). `settings` say how the pages are sent.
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
        plan,
        ..
    } = labels;
    if plan.cut_first {
        cut(session, settings, plan.waits_between(bluetooth), reporter)?;
    }
    let settings = plan.page_settings(PageSettings {
        margin_dots: labels.margin,
        ..settings
    });
    // the label and copy of the page before, if its errors can only come later
    let mut unconfirmed = None;
    for planned in plan.pages(bluetooth) {
        let this = (planned.label, planned.copy);
        let before = unconfirmed.unwrap_or(this);
        // FR-EXT-08: an error names the record, from which the rest can be printed
        let located = |error: PrinterError| {
            let (label, copy) = match error {
                PrinterError::Print(PrintError::BeforePage(_)) => before,
                _ => this,
            };
            rendered.located(request, label, copy, error)
        };
        if planned.starts_job {
            let next = session.next_job().map_err(PrinterError::Print);
            next.map_err(located)?;
        }
        let page = Page {
            image: planned.image,
            first: planned.is_first(),
            continued: planned.continued,
            settings: PageSettings {
                chain: planned.chain,
                ..settings
            },
        };
        print_page(session, &page, planned.wait, reporter).map_err(located)?;
        unconfirmed = (!planned.wait).then_some(this);
        let place_of = |label| rendered.place(request, label);
        if request.settings.verbose
            && let Some(label) = plan.done(&planned, place_of)
        {
            reporter.report(Event::LabelDone {
                label,
                printed: planned.wait,
            });
        }
    }
    Ok(Outcome::Printed {
        pages: plan.total(),
    })
}

/// Cuts at once (FR-CUT): one white raster line of the print width, then 1A (E26). `wait`: until the
/// printer reports the end.
pub(super) fn cut(
    session: &mut Session<'_>,
    settings: PageSettings,
    wait: bool,
    reporter: &mut dyn Reporter,
) -> Result<(), PrinterError> {
    let page = Page {
        image: &RasterImage::blank(1, settings.tape_px),
        first: true,
        continued: false,
        // A cut of its own is a full cut (FR-PRN-09), also with --chain, which would keep the
        // printer from cutting (FR-CUT, Q-256).
        settings: PageSettings {
            half_cut: false,
            chain: false,
            ..settings
        },
    };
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

/// Adapter render image → protocol raster image (NFR-12).
pub fn raster_image(label: &Bitmap) -> RasterImage {
    RasterImage::from_fn(label.width(), label.height(), |x, y| label.get(x, y))
}
