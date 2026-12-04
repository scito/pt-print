//! Rendering a whole label: jobs in order, joined horizontally (FA-OUT-01), middle mark.

use crate::bitmap::Bitmap;
use crate::font::{FontError, FontProvider, FontSpec};
use crate::image::{ImageError, ImageSource};
use crate::job::Job;
use crate::text::{Align, Face, TextEngine, TextError, TextEvent, TextStyle, render_text};
use crate::{image, marks};

/// Global settings for rendering a label.
#[derive(Debug, Clone)]
pub struct LabelStyle {
    /// Tape width in pixels.
    pub print_width: u32,
    /// Render dpi (E1: printer dpi; 180 with `--force-tape-width`; `--lp-dpi` for `lp`).
    pub dpi: u32,
    /// `--font`.
    pub font: String,
    /// `--font-size`.
    pub font_size: i64,
    /// `--font-margin`.
    pub font_margin: i64,
    /// `-a`.
    pub align: Align,
    /// `-M`.
    pub middlemark: bool,
}

/// What happened while rendering; the CLI turns events into output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderEvent {
    /// The platform font lookup is not available (FA-TXT-03).
    FontLookupUnavailable,
    /// The font file used (FA-TXT-03, `--debug`).
    UsingFontFile(std::path::PathBuf),
    /// Font size events of a text block (FA-TXT-04).
    Text(TextEvent),
}

/// Errors when rendering a label.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    /// Font not found or unknown style (FA-TXT-03).
    #[error(transparent)]
    Font(#[from] FontError),
    /// A text block could not be rendered (FA-TXT-04/05).
    #[error(transparent)]
    Text(#[from] TextError),
    /// An image could not be loaded (FA-IMG-03).
    #[error(transparent)]
    Image(#[from] ImageError),
}

/// Renders all jobs into one image; `None` if there is nothing to render (FA-OUT-01, FA-OUT-02).
///
/// # Errors
/// [`RenderError`] from fonts, text or images.
pub fn render_label(
    jobs: &[Job],
    style: &LabelStyle,
    fonts: &mut dyn FontProvider,
    images: &mut dyn ImageSource,
    events: &mut Vec<RenderEvent>,
) -> Result<Option<Bitmap>, RenderError> {
    let mut engine = TextEngine::new();
    let mut face: Option<Face> = None;
    let mut parts = Vec::with_capacity(jobs.len());
    for job in jobs {
        let part = match job {
            Job::Text(lines) => {
                let face = match &mut face {
                    Some(face) => face,
                    None => face.insert(load_face(&style.font, fonts, events)?),
                };
                let text_style = TextStyle {
                    print_width: style.print_width,
                    dpi: style.dpi,
                    font_size: style.font_size,
                    font_margin: style.font_margin,
                    align: style.align,
                };
                let mut text_events = Vec::new();
                let result = render_text(&mut engine, face, lines, &text_style, &mut text_events);
                events.extend(text_events.into_iter().map(RenderEvent::Text));
                result?
            }
            Job::Image { path, scaled } => {
                image::load(images, path, scaled.then_some(style.print_width))?
            }
            Job::Cutmark => marks::cutmark(style.print_width),
            Job::Pad(length) => marks::padding(style.print_width, *length),
        };
        parts.push(part);
    }
    let label = join(&parts);
    Ok(if style.middlemark {
        Some(marks::middlemark(label, style.print_width, style.dpi))
    } else {
        label
    })
}

fn load_face(
    font: &str,
    fonts: &mut dyn FontProvider,
    events: &mut Vec<RenderEvent>,
) -> Result<Face, RenderError> {
    let spec = FontSpec::parse(font)?;
    if matches!(spec, FontSpec::Name { .. }) && !fonts.lookup_available() {
        events.push(RenderEvent::FontLookupUnavailable);
    }
    let data = fonts.load(&spec)?;
    if let Some(path) = &data.path {
        events.push(RenderEvent::UsingFontFile(path.clone()));
    }
    Face::new(data).ok_or_else(|| RenderError::Font(FontError::NotFound(font.to_owned())))
}

/// Joins images horizontally; height = highest part, top-aligned (FA-OUT-01).
pub fn join(parts: &[Bitmap]) -> Option<Bitmap> {
    let width: u32 = parts.iter().map(Bitmap::width).sum();
    let height = parts.iter().map(Bitmap::height).max().unwrap_or(0);
    if width == 0 || height == 0 {
        return None;
    }
    let mut label = Bitmap::new(width, height);
    let mut offset = 0;
    for part in parts {
        for y in 0..part.height() {
            for x in 0..part.width() {
                if part.get(x, y) {
                    label.set(offset + x, y, true);
                }
            }
        }
        offset += part.width();
    }
    Some(label)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::SystemFonts;
    use crate::image::FileImageSource;

    fn style() -> LabelStyle {
        LabelStyle {
            print_width: 20,
            dpi: 180,
            font: "Roboto".into(),
            font_size: 0,
            font_margin: 0,
            align: Align::Left,
            middlemark: false,
        }
    }

    fn render(jobs: &[Job], style: &LabelStyle) -> Result<Option<Bitmap>, RenderError> {
        let mut fonts = SystemFonts::from_paths(Vec::<std::path::PathBuf>::new());
        render_label(
            jobs,
            style,
            &mut fonts,
            &mut FileImageSource::new(std::io::empty()),
            &mut Vec::new(),
        )
    }

    #[test]
    fn fa_out_01_join_in_order() {
        let label = render(&[Job::Cutmark, Job::Pad(3), Job::Cutmark], &style())
            .unwrap()
            .unwrap();
        assert_eq!((label.width(), label.height()), (21, 20));
        assert!(label.get(5, 3) && label.get(17, 3));
    }

    #[test]
    fn fa_out_01_top_aligned_with_higher_part() {
        let mut tall = Bitmap::new(1, 4);
        tall.set(0, 3, true);
        let label = join(&[Bitmap::new(2, 2), tall]).unwrap();
        assert_eq!((label.width(), label.height()), (3, 4));
        assert!(label.get(2, 3));
    }

    #[test]
    fn fa_out_02_nothing_to_render() {
        assert_eq!(render(&[], &style()).unwrap(), None);
    }

    #[test]
    fn fa_mrk_03_middlemark_without_jobs() {
        let label = render(
            &[],
            &LabelStyle {
                middlemark: true,
                ..style()
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(label.width(), 7);
    }

    #[test]
    fn fa_txt_03_fonts_only_loaded_for_text() {
        // no fonts available, but no text job either
        assert!(render(&[Job::Pad(5)], &style()).is_ok());
        let error = render(&[Job::Text(vec!["x".into()])], &style()).unwrap_err();
        assert_eq!(error.to_string(), "font 'Roboto' not found");
    }

    #[test]
    fn fa_img_03_missing_image() {
        let jobs = [Job::Image {
            path: "/no/such.png".into(),
            scaled: false,
        }];
        assert_eq!(
            render(&jobs, &style()).unwrap_err().to_string(),
            "failed to load image file"
        );
    }

    mod golden {
        use super::*;
        use crate::image::ImageSource;
        use crate::testing::assert_golden;

        /// Serves one in-memory PNG for every path.
        struct OneImage(Vec<u8>);

        impl ImageSource for OneImage {
            fn read(&mut self, _path: &std::path::Path) -> std::io::Result<Vec<u8>> {
                Ok(self.0.clone())
            }
        }

        /// A 40x100 test image: black frame, grey diagonal, transparent corner.
        fn test_png() -> Vec<u8> {
            let image = ::image::RgbaImage::from_fn(40, 100, |x, y| {
                if x == 0 || y == 0 || x == 39 || y == 99 {
                    ::image::Rgba([0, 0, 0, 255])
                } else if x * 5 / 2 == y {
                    ::image::Rgba([100, 100, 100, 255])
                } else if x > 30 && y > 90 {
                    ::image::Rgba([0, 0, 0, 0])
                } else {
                    ::image::Rgba([255, 255, 255, 255])
                }
            });
            let mut bytes = Vec::new();
            image
                .write_to(
                    &mut std::io::Cursor::new(&mut bytes),
                    ::image::ImageFormat::Png,
                )
                .unwrap();
            bytes
        }

        fn label(jobs: &[Job], style: &LabelStyle) -> Bitmap {
            let mut fonts = SystemFonts::from_paths([concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fonts"
            )]);
            render_label(
                jobs,
                style,
                &mut fonts,
                &mut OneImage(test_png()),
                &mut Vec::new(),
            )
            .unwrap()
            .unwrap()
        }

        fn tape_12mm() -> LabelStyle {
            LabelStyle {
                print_width: 76,
                ..style()
            }
        }

        fn text(lines: &[&str]) -> Job {
            Job::Text(lines.iter().map(|line| (*line).to_owned()).collect())
        }

        #[test]
        fn fa_txt_05_one_to_four_lines() {
            let cases: [&[&str]; 4] = [
                &["Hallo"],
                &["Hallo", "Welt"],
                &["Ag", "Bx", "Cy"],
                &["1", "2", "3", "4"],
            ];
            for lines in cases {
                let name = format!("fa-txt-05-{}-lines", lines.len());
                assert_golden(&name, &label(&[text(lines)], &tape_12mm()));
            }
        }

        #[test]
        fn fa_txt_05_alignment() {
            for (align, name) in [(Align::Center, "center"), (Align::Right, "right")] {
                let style = LabelStyle {
                    align,
                    ..tape_12mm()
                };
                assert_golden(
                    &format!("fa-txt-05-align-{name}"),
                    &label(&[text(&["Hallo Welt", "x"])], &style),
                );
            }
        }

        #[test]
        fn fa_txt_04_fixed_size_and_style() {
            let style = LabelStyle {
                font: "Roboto:bold:italic".into(),
                font_size: 20,
                ..tape_12mm()
            };
            assert_golden(
                "fa-txt-04-fixed-bold-italic",
                &label(&[text(&["Fix"])], &style),
            );
        }

        #[test]
        fn fa_img_01_unscaled_and_scaled() {
            let image = |scaled| Job::Image {
                path: "x.png".into(),
                scaled,
            };
            assert_golden("fa-img-01-unscaled", &label(&[image(false)], &tape_12mm()));
            assert_golden("fa-img-02-scaled", &label(&[image(true)], &tape_12mm()));
        }

        #[test]
        fn fa_mrk_compose_with_middlemark() {
            let jobs = [Job::Cutmark, text(&["Mid"]), Job::Pad(10), Job::Cutmark];
            let style = LabelStyle {
                middlemark: true,
                ..tape_12mm()
            };
            assert_golden("fa-mrk-03-compose-middlemark", &label(&jobs, &style));
        }
    }
}
