// SPDX-License-Identifier: GPL-3.0-only
//! QR codes as print commands (FR-QR-01, NFR-BC-01).

use std::fmt;

use qrcode::types::QrError as LibraryError;
use qrcode::{Color, EcLevel, QrCode};

use crate::bitmap::Bitmap;
use crate::length::px_to_mm;

/// Error correction level of `--qr-ecc` (FR-QR-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QrEcc {
    /// About 7 % of the code may be damaged.
    L,
    /// About 15 % (default).
    #[default]
    M,
    /// About 25 %.
    Q,
    /// About 30 %.
    H,
}

impl QrEcc {
    /// Parses `L`, `M`, `Q`, `H` or `low`, `medium`, `quartile`, `high`, in any case (Q-187).
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "l" | "low" => Some(Self::L),
            "m" | "medium" => Some(Self::M),
            "q" | "quartile" => Some(Self::Q),
            "h" | "high" => Some(Self::H),
            _ => None,
        }
    }

    fn level(self) -> EcLevel {
        match self {
            Self::L => EcLevel::L,
            Self::M => EcLevel::M,
            Self::Q => EcLevel::Q,
            Self::H => EcLevel::H,
        }
    }
}

impl fmt::Display for QrEcc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::L => "L",
            Self::M => "M",
            Self::Q => "Q",
            Self::H => "H",
        })
    }
}

/// Errors when rendering a QR code (FR-QR-01).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QrError {
    /// `-Q ""`.
    #[error("QR code content must not be empty")]
    Empty,
    /// The modules plus quiet zone do not fit across the tape (`m < 1`).
    #[error("QR code too large for the tape: {modules} modules, {print_width} px")]
    TooLarge {
        /// Modules per side.
        modules: u32,
        /// Tape width in pixels.
        print_width: u32,
    },
    /// Modules of 1 px; with `-f` a warning (Q-181, FR-CLI-14).
    #[error("QR code modules are only 1 px ({} mm), may be hard to scan", dot_mm(*.dpi))]
    SmallModules {
        /// Resolution across the tape.
        dpi: u32,
    },
    /// The content does not fit into a QR code of version 40 (Q-87).
    #[error("QR code content too long for --qr-ecc {0}")]
    TooLong(QrEcc),
}

/// The size of a dot in mm with two decimals.
fn dot_mm(dpi: u32) -> String {
    format!("{:.2}", px_to_mm(1, dpi))
}

/// The space for a QR code across the tape and the white around it, which counts for the quiet
/// zone (Q-181).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Across {
    /// Rows for the code.
    pub space: u32,
    /// White rows above the space: margin, strip at the edge of the tape or gap of a frame.
    pub above: u32,
    /// White rows below the space.
    pub below: u32,
}

impl From<u32> for Across {
    /// A space without white around it.
    fn from(space: u32) -> Self {
        Self {
            space,
            above: 0,
            below: 0,
        }
    }
}

impl Across {
    /// The first row of a code of `size` rows, centred in the space.
    fn top(self, size: u32) -> u32 {
        (self.space - size) / 2
    }

    /// The largest module size at which `modules` fit into the space with the quiet zone above
    /// and below them; `None` if not even 1 px fits.
    fn module(self, modules: u32) -> Option<u32> {
        (1..=self.space / modules.max(1)).rev().find(|module| {
            let size = modules * module;
            let top = self.top(size);
            let bottom = self.space - size - top;
            let quiet = QUIET_ZONE * module;
            self.above.saturating_add(top) >= quiet && self.below.saturating_add(bottom) >= quiet
        })
    }
}

/// A rendered QR code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedQr {
    /// The code with its quiet zone, as high as the space.
    pub bitmap: Bitmap,
    /// Size of a module in px.
    pub module: u32,
}

/// Modules of the quiet zone across the tape and at the start and end of the label (Q-72; the
/// standard asks for 4).
const QUIET_ZONE: u32 = 1;

/// Modules of the quiet zone towards a neighbouring job along the tape (Q-88).
const QUIET_ZONE_NEIGHBOUR: u32 = 4;

/// Which sides of a QR code along the tape have another print command next to them (Q-88).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Neighbours {
    /// A job before the code.
    pub before: bool,
    /// A job after the code.
    pub after: bool,
}

impl Neighbours {
    fn quiet_zone(present: bool) -> u32 {
        if present {
            QUIET_ZONE_NEIGHBOUR
        } else {
            QUIET_ZONE
        }
    }
}

/// Renders `content` as a QR code across the tape: the largest whole module size that fits,
/// centred in the space, with a quiet zone of 1 module, for which the white around the space
/// counts (Q-181); along the tape 1 module, or 4 modules towards a neighbour (FR-QR-01, Q-88).
///
/// # Errors
/// [`QrError`] for empty content, content too long for any QR code or a tape too narrow.
pub fn render_qr(
    content: &str,
    ecc: QrEcc,
    across: impl Into<Across>,
    neighbours: Neighbours,
) -> Result<RenderedQr, QrError> {
    let across = across.into();
    if content.is_empty() {
        return Err(QrError::Empty);
    }
    // With automatic version and byte mode for any UTF-8, the only error left is data too long
    // for version 40.
    let code = QrCode::with_error_correction_level(content, ecc.level())
        .map_err(|_: LibraryError| QrError::TooLong(ecc))?;
    // A QR code has at most 177 modules per side.
    let modules = u32::try_from(code.width()).unwrap_or(u32::MAX);
    let module = across.module(modules).ok_or(QrError::TooLarge {
        modules,
        print_width: across.space,
    })?;
    let top = across.top(modules * module);
    let before = Neighbours::quiet_zone(neighbours.before);
    let after = Neighbours::quiet_zone(neighbours.after);
    let mut bitmap = Bitmap::new((before + modules + after) * module, across.space);
    for row in 0..modules {
        for column in 0..modules {
            if code[(column as usize, row as usize)] != Color::Dark {
                continue;
            }
            let (x0, y0) = ((before + column) * module, top + row * module);
            for y in y0..y0 + module {
                for x in x0..x0 + module {
                    bitmap.set(x, y, true);
                }
            }
        }
    }
    Ok(RenderedQr { bitmap, module })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decodes the QR code in `bitmap` with `rqrr` (NFR-BC-01).
    fn decode(bitmap: &Bitmap) -> Vec<String> {
        // rqrr needs a light border around the code; add 4 px.
        let border = 4;
        let width = bitmap.width() + 2 * border;
        let height = bitmap.height() + 2 * border;
        let mut image =
            rqrr::PreparedImage::prepare_from_greyscale(width as usize, height as usize, |x, y| {
                let (x, y) = (u32::try_from(x).unwrap(), u32::try_from(y).unwrap());
                let inside = (border..bitmap.width() + border).contains(&x)
                    && (border..bitmap.height() + border).contains(&y);
                if inside && bitmap.get(x - border, y - border) {
                    0
                } else {
                    255
                }
            });
        image
            .detect_grids()
            .into_iter()
            .filter_map(|grid| grid.decode().ok().map(|(_, text)| text))
            .collect()
    }

    #[test]
    fn nfr_bc_01_decodes_back() {
        for ecc in [QrEcc::L, QrEcc::M, QrEcc::Q, QrEcc::H] {
            for width in [76, 128] {
                let content = "https://example.ch/grüezi";
                let bitmap = render_qr(content, ecc, width, Neighbours::default())
                    .unwrap()
                    .bitmap;
                assert_eq!(decode(&bitmap), [content], "{ecc} {width}");
            }
        }
    }

    #[test]
    fn fr_qr_01_geometry() {
        // "1" with ECC M is version 1: 21 modules; 23 modules incl. quiet zone.
        let bitmap = render_qr("1", QrEcc::M, 76, Neighbours::default())
            .unwrap()
            .bitmap;
        let module = 76 / 23;
        assert_eq!(module, 3);
        assert_eq!(bitmap.width(), 23 * module);
        assert_eq!(bitmap.height(), 76);
        let top = (76 - 21 * module) / 2;
        // Quiet zone before the code and above it is white; the finder pattern starts dark.
        assert!((0..module).all(|x| (0..76).all(|y| !bitmap.get(x, y))));
        assert!((0..top).all(|y| (0..bitmap.width()).all(|x| !bitmap.get(x, y))));
        assert!(bitmap.get(module, top));
        assert!(bitmap.get(module + 7 * module - 1, top + 7 * module - 1));
        assert!(!bitmap.get(module + 7 * module, top));
        // The last module column is the end of the top-right finder pattern; the quiet zone
        // after it is white.
        assert!(bitmap.get(22 * module - 1, top));
        assert!((22 * module..23 * module).all(|x| (0..76).all(|y| !bitmap.get(x, y))));
    }

    #[test]
    fn q_88_quiet_zone_towards_neighbours() {
        // 21 modules, m = 3 on 76 px.
        let alone = render_qr("1", QrEcc::M, 76, Neighbours::default())
            .unwrap()
            .bitmap;
        let both = Neighbours {
            before: true,
            after: true,
        };
        let between = render_qr("1", QrEcc::M, 76, both).unwrap().bitmap;
        assert_eq!(alone.width(), (1 + 21 + 1) * 3);
        assert_eq!(between.width(), (4 + 21 + 4) * 3);
        // The code itself is the same, shifted by 3 modules.
        for y in 0..76 {
            for x in 0..21 * 3 {
                assert_eq!(alone.get(3 + x, y), between.get(12 + x, y), "{x} {y}");
            }
        }
        assert!((0..12).all(|x| (0..76).all(|y| !between.get(x, y))));
        let after = Neighbours {
            before: false,
            after: true,
        };
        assert_eq!(
            render_qr("1", QrEcc::M, 76, after).unwrap().bitmap.width(),
            (1 + 21 + 4) * 3
        );
    }

    #[test]
    fn fr_qr_01_empty() {
        assert_eq!(
            render_qr("", QrEcc::M, 76, Neighbours::default()),
            Err(QrError::Empty)
        );
        assert_eq!(
            QrError::Empty.to_string(),
            "QR code content must not be empty"
        );
    }

    #[test]
    fn fr_qr_01_too_large_for_the_tape() {
        let error = render_qr("1", QrEcc::M, 22, Neighbours::default()).unwrap_err();
        assert_eq!(
            error,
            QrError::TooLarge {
                modules: 21,
                print_width: 22
            }
        );
        assert_eq!(
            error.to_string(),
            "QR code too large for the tape: 21 modules, 22 px"
        );
        assert!(render_qr("1", QrEcc::M, 23, Neighbours::default()).is_ok());
    }

    #[test]
    fn q_181_white_around_the_space_counts_for_the_quiet_zone() {
        // 25 modules
        let content = "https://example.ch";
        let module = |space, above, below| {
            let across = Across {
                space,
                above,
                below,
            };
            let code = render_qr(content, QrEcc::M, across, Neighbours::default()).unwrap();
            assert_eq!(code.bitmap.height(), space);
            assert_eq!(decode(&code.bitmap), [content], "{across:?}");
            code.module
        };
        assert_eq!(module(76, 0, 0), 2);
        // 75 rows; 1 row stays, at the bottom
        assert_eq!(module(76, 4, 4), 3);
        assert_eq!(module(76, 3, 2), 3);
        // both sides need 1 module
        assert_eq!(module(76, 2, 4), 2);
        assert_eq!(module(76, 4, 1), 2);
        // white around it never makes the code larger than the space
        assert_eq!(module(74, 100, 100), 2);
    }

    #[test]
    fn q_181_message_for_small_modules() {
        let message = |dpi| QrError::SmallModules { dpi }.to_string();
        assert_eq!(
            message(180),
            "QR code modules are only 1 px (0.14 mm), may be hard to scan"
        );
        assert_eq!(
            message(360),
            "QR code modules are only 1 px (0.07 mm), may be hard to scan"
        );
    }

    #[test]
    fn fr_qr_01_too_long() {
        let content = "x".repeat(3000);
        let error = render_qr(&content, QrEcc::H, 128, Neighbours::default()).unwrap_err();
        assert_eq!(error, QrError::TooLong(QrEcc::H));
        assert_eq!(error.to_string(), "QR code content too long for --qr-ecc H");
    }

    #[test]
    fn fr_qr_01_ecc_parse_and_display() {
        for ecc in [QrEcc::L, QrEcc::M, QrEcc::Q, QrEcc::H] {
            assert_eq!(QrEcc::parse(&ecc.to_string()), Some(ecc));
        }
        // Q-187: words and any case
        for (text, ecc) in [("m", QrEcc::M), ("Low", QrEcc::L), ("quartile", QrEcc::Q)] {
            assert_eq!(QrEcc::parse(text), Some(ecc));
        }
        assert_eq!(QrEcc::parse("med"), None);
        assert_eq!(QrEcc::parse(""), None);
        assert_eq!(QrEcc::default(), QrEcc::M);
    }
}
