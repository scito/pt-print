// SPDX-License-Identifier: GPL-3.0-only
//! Typed printer commands (NFR-13): the only place that knows command bytes.
//!
//! Every command names its section in the Brother reference ("Ref."). Commands that only the C
//! version sends (models without reference, FR-PRN-02) say so instead.

use std::fmt::Write as _;

use crate::packbits;
use crate::status::Status;

/// Number of invalidate bytes at the start of a job (Ref. 2.1, FR-USB-02).
pub const INVALIDATE_LEN: usize = 100;

/// `ESC i z` n1 flag: media type valid (Ref. 4 "ESC i z").
pub const PI_KIND: u8 = 0x02;
/// `ESC i z` n1 flag: media width valid.
pub const PI_WIDTH: u8 = 0x04;
/// `ESC i z` n1 flag: media length valid.
pub const PI_LENGTH: u8 = 0x08;
/// `ESC i z` n1 flag: printer recovery always on.
pub const PI_RECOVER: u8 = 0x80;

/// `ESC i M` bit 6: auto cut (Ref. 4 "ESC i M").
pub const MODE_AUTO_CUT: u8 = 0x40;

/// `ESC i K` bit 2: half cut, the tape but not its backing (Ref. 4, Ref-P900, Ref-E5 "ESC i K";
/// FR-PRN-09).
pub const ADVANCED_HALF_CUT: u8 = 0x04;
/// `ESC i K` bit 3: no chain printing, feed and cut after the last page (Ref. 4 "ESC i K").
pub const ADVANCED_NO_CHAIN: u8 = 0x08;
/// `ESC i K` bit 6: high resolution printing (Ref. 4 "ESC i K", 2.3.1; FR-PRN-07).
pub const ADVANCED_HIGH_RESOLUTION: u8 = 0x40;

/// `ESC i z` n2 for high resolution on models that print it on laminated tape only (Ref-P900,
/// Ref-E5 4 "ESC i z"; FR-PRN-07).
pub const MEDIA_TYPE_HIGH_RESOLUTION: u8 = 0x09;

/// Compression of raster data (Ref. 4 "M").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compression {
    /// `4D 00`.
    None,
    /// `4D 02`: TIFF PackBits.
    Tiff,
}

/// A command to the printer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// 100 × `00` then `ESC @`, sent as one packet (Ref. 2.1, 4 "NULL", "ESC @"; FR-USB-02).
    InvalidateAndInitialize,
    /// `ESC i S` (Ref. 4 "ESC i S").
    StatusRequest,
    /// `ESC i a 01`: switch to raster mode (Ref. 4 "ESC i a"; E17).
    RasterMode,
    /// `ESC i R 01`: raster start of the C version for models without `P7` (not in the reference).
    LegacyRasterStart,
    /// `ESC i ! n`: automatic status notification; `true` = notify (Ref. 4 "ESC i !"; E27).
    AutoStatusNotification(bool),
    /// `ESC i z n1…n10` (Ref. 4 "ESC i z"; E18, FR-PRN-02 step 5).
    PrintInformation {
        /// n1: valid flags.
        valid: u8,
        /// n2: media type.
        media_type: u8,
        /// n3: media width in mm.
        width_mm: u8,
        /// n5–n8: number of raster lines.
        raster_lines: u32,
        /// n9: `0` first page, `1` other pages (C version: `2` with `D460BT_MAGIC`).
        page: u8,
    },
    /// `ESC i M n` (Ref. 4 "ESC i M"; `--auto-cut` sends auto cut, E19).
    VariousMode(u8),
    /// `ESC i A n`: cut each n labels with auto cut (Ref-P900, Ref-E5 4 "ESC i A"; FR-OUT-05).
    CutEach(u8),
    /// `ESC i K n`: advanced mode settings (Ref. 4 "ESC i K"; FR-PRN-07, FR-PRN-09).
    AdvancedMode(u8),
    /// `ESC i d n1 n2`: margin in dots (Ref. 2.3.3, 4 "ESC i d"; FR-PRN-05).
    Margin(u16),
    /// `M n` (Ref. 4 "M").
    Compression(Compression),
    /// `G n1 n2 d1…dk` with already encoded data (Ref. 4 "G").
    Raster(Vec<u8>),
    /// `Z`: a raster line with all pins 0, only with TIFF compression (Ref. 4 "Z"; FR-PRN-08).
    ZeroRaster,
    /// `FF`: end of a page that is not the last (Ref. 4 "FF").
    Print,
    /// `Control-Z`: end of the last page, feed and cut (Ref. 4 "Control-Z").
    PrintWithFeed,
    /// `1B 69 64 01 00 4D 00`: PT-D460BT family (C version, FR-PRN-02 step 6).
    D460btMagic,
    /// `1B 69 4B 00 00`: chain on the PT-D460BT family, 5 bytes (C version, E11).
    D460btChain,
}

impl Command {
    /// The bytes of the command.
    ///
    /// ```
    /// use pt_print_protocol::command::Command;
    ///
    /// let info = Command::PrintInformation {
    ///     valid: 0x84, media_type: 0x00, width_mm: 24, raster_lines: 682, page: 0,
    /// };
    /// assert_eq!(info.encode(), [0x1B, 0x69, 0x7A, 0x84, 0x00, 0x18, 0x00, 0xAA, 0x02, 0x00, 0x00, 0x00, 0x00]);
    /// ```
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Self::InvalidateAndInitialize => {
                let mut bytes = vec![0x00; INVALIDATE_LEN];
                bytes.extend([0x1B, 0x40]);
                bytes
            }
            Self::StatusRequest => vec![0x1B, 0x69, 0x53],
            Self::RasterMode => vec![0x1B, 0x69, 0x61, 0x01],
            Self::LegacyRasterStart => vec![0x1B, 0x69, 0x52, 0x01],
            Self::AutoStatusNotification(notify) => vec![0x1B, 0x69, 0x21, u8::from(!notify)],
            Self::PrintInformation {
                valid,
                media_type,
                width_mm,
                raster_lines,
                page,
            } => {
                let mut bytes = vec![0x1B, 0x69, 0x7A, *valid, *media_type, *width_mm, 0x00];
                bytes.extend(raster_lines.to_le_bytes());
                bytes.extend([*page, 0x00]);
                bytes
            }
            Self::VariousMode(mode) => vec![0x1B, 0x69, 0x4D, *mode],
            Self::CutEach(n) => vec![0x1B, 0x69, 0x41, *n],
            Self::AdvancedMode(mode) => vec![0x1B, 0x69, 0x4B, *mode],
            Self::Margin(dots) => {
                let [low, high] = dots.to_le_bytes();
                vec![0x1B, 0x69, 0x64, low, high]
            }
            Self::Compression(Compression::None) => vec![0x4D, 0x00],
            Self::Compression(Compression::Tiff) => vec![0x4D, 0x02],
            Self::Raster(data) => {
                let [low, high] = u16::try_from(data.len()).unwrap_or(u16::MAX).to_le_bytes();
                let mut bytes = vec![0x47, low, high];
                bytes.extend_from_slice(data);
                bytes
            }
            Self::ZeroRaster => vec![0x5A],
            Self::Print => vec![0x0C],
            Self::PrintWithFeed => vec![0x1A],
            Self::D460btMagic => vec![0x1B, 0x69, 0x64, 0x01, 0x00, 0x4D, 0x00],
            Self::D460btChain => vec![0x1B, 0x69, 0x4B, 0x00, 0x00],
        }
    }

    /// A raster line as the C version sends it (FR-PRN-01, E24): with PackBits one literal run,
    /// otherwise the plain bytes.
    pub fn raster_line(line: &[u8], packbits: bool) -> Self {
        if packbits {
            Self::Raster(packbits::literal(line))
        } else {
            Self::Raster(line.to_vec())
        }
    }

    /// A raster line with `--compress` (FR-PRN-08): `Z` if all pins are 0, otherwise the
    /// compressed line (Ref. 4 "M", "G", "Z").
    pub fn compressed_raster_line(line: &[u8]) -> Self {
        if line.iter().all(|&byte| byte == 0) {
            Self::ZeroRaster
        } else {
            Self::Raster(packbits::compress_line(line))
        }
    }
}

/// Describes the bytes of one `write` call, one command per line: bytes, name, reference
/// (NFR-14 snapshots, `--debug`).
pub fn annotate_write(bytes: &[u8]) -> Vec<String> {
    // Commands of the C version that only make sense as a whole write.
    if bytes == Command::D460btChain.encode() {
        return vec![line(
            bytes,
            "ESC i K 00 00",
            "PT-D460BT chain, 5 bytes (C version, E11)",
        )];
    }
    if bytes == Command::D460btMagic.encode() {
        return vec![line(bytes, "ESC i d ..", "PT-D460BT magic (C version)")];
    }
    let mut lines = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let (len, text) = describe(rest);
        lines.push(text);
        rest = &rest[len.min(rest.len())..];
    }
    lines
}

/// Describes a status reply read from the printer, marked with `<<`.
pub fn annotate_read(bytes: &[u8]) -> String {
    let summary = match Status::parse(bytes) {
        Ok(status) => status.summary(),
        Err(error) => error.to_string(),
    };
    format!("<< {}   {summary}", hex(bytes))
}

/// Whether `bytes`, as written to the printer, are a raster line: `G` (Ref. 4 "G") or `Z`
/// (Ref. 4 "Z"). `--debug` leaves them out (Q-59).
pub fn is_raster_line(bytes: &[u8]) -> bool {
    matches!(bytes.first(), Some(0x47 | 0x5A))
}

fn describe(bytes: &[u8]) -> (usize, String) {
    let zeros = bytes.iter().take_while(|&&b| b == 0).count();
    if zeros > 0 {
        let text = format!("00 × {zeros}   invalidate   (Ref. 4 \"NULL\")");
        return (zeros, text);
    }
    let fixed = |len: usize, name: &str, what: &str| -> (usize, String) {
        let len = len.min(bytes.len());
        (len, line(&bytes[..len], name, what))
    };
    match bytes {
        [0x1B, 0x40, ..] => fixed(2, "ESC @", "initialize   (Ref. 4 \"ESC @\")"),
        [0x1B, 0x69, 0x53, ..] => fixed(
            3,
            "ESC i S",
            "status information request   (Ref. 4 \"ESC i S\")",
        ),
        [0x1B, 0x69, 0x61, ..] => {
            fixed(4, "ESC i a", "switch to raster mode   (Ref. 4 \"ESC i a\")")
        }
        [0x1B, 0x69, 0x52, ..] => fixed(4, "ESC i R", "raster start (C version, not in Ref.)"),
        [0x1B, 0x69, 0x21, n, ..] => {
            let what = if *n == 0 { "notify" } else { "do not notify" };
            fixed(
                4,
                "ESC i !",
                &format!("automatic status notification: {what}   (Ref. 4 \"ESC i !\")"),
            )
        }
        [0x1B, 0x69, 0x7A, rest @ ..] if rest.len() >= 10 => {
            let lines = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]);
            let what = format!(
                "print information: flags {:02X}, media type {:02X}, width {} mm, {lines} raster lines, page {}   (Ref. 4 \"ESC i z\")",
                rest[0], rest[1], rest[2], rest[8]
            );
            fixed(13, "ESC i z", &what)
        }
        [0x1B, 0x69, 0x4D, n, ..] => fixed(
            4,
            "ESC i M",
            &format!(
                "various mode: auto cut {}   (Ref. 4 \"ESC i M\")",
                on_off(n & MODE_AUTO_CUT)
            ),
        ),
        [0x1B, 0x69, 0x4B, n, ..] => fixed(
            4,
            "ESC i K",
            &format!(
                "advanced mode {n:02X}: half cut {}, no chain {}, high resolution {}   (Ref. 4 \"ESC i K\")",
                on_off(n & ADVANCED_HALF_CUT),
                on_off(n & ADVANCED_NO_CHAIN),
                on_off(n & ADVANCED_HIGH_RESOLUTION)
            ),
        ),
        [0x1B, 0x69, 0x41, n, ..] => fixed(
            4,
            "ESC i A",
            &format!("cut each {n} labels   (Ref. 4 \"ESC i A\")"),
        ),
        [0x1B, 0x69, 0x64, low, high, ..] => {
            let dots = u16::from_le_bytes([*low, *high]);
            fixed(
                5,
                "ESC i d",
                &format!("margin {dots} dots   (Ref. 4 \"ESC i d\")"),
            )
        }
        [0x4D, n, ..] => {
            let what = match n {
                0x00 => "no compression",
                0x02 => "TIFF (PackBits) compression",
                _ => "reserved compression",
            };
            fixed(2, "M", &format!("{what}   (Ref. 4 \"M\")"))
        }
        [0x47, low, high, ..] => {
            let k = usize::from(u16::from_le_bytes([*low, *high]));
            fixed(
                3 + k,
                "G",
                &format!("raster line, {k} bytes   (Ref. 4 \"G\")"),
            )
        }
        [0x5A, ..] => fixed(1, "Z", "zero raster line   (Ref. 4 \"Z\")"),
        [0x0C, ..] => fixed(1, "FF", "print, end of page   (Ref. 4 \"FF\")"),
        [0x1A, ..] => fixed(
            1,
            "Control-Z",
            "print with feeding, end of last page   (Ref. 4 \"Control-Z\")",
        ),
        _ => fixed(bytes.len(), "?", "unknown bytes"),
    }
}

fn on_off(bit: u8) -> &'static str {
    if bit == 0 { "off" } else { "on" }
}

fn line(bytes: &[u8], name: &str, what: &str) -> String {
    format!("{}   {name}  {what}", hex(bytes))
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 3);
    for (index, byte) in bytes.iter().enumerate() {
        if index > 0 {
            text.push(' ');
        }
        let _ = write!(text, "{byte:02X}");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_13_print_information_example_ref_2_1() {
        // 100 mm on 24 mm tape, 180 dpi: 682 raster lines
        let info = Command::PrintInformation {
            valid: PI_WIDTH | PI_RECOVER,
            media_type: 0x00,
            width_mm: 24,
            raster_lines: 682,
            page: 0,
        };
        assert_eq!(
            info.encode(),
            [
                0x1B, 0x69, 0x7A, 0x84, 0x00, 0x18, 0x00, 0xAA, 0x02, 0x00, 0x00, 0x00, 0x00
            ]
        );
    }

    #[test]
    fn fr_usb_02_invalidate_and_initialize_ref_2_1() {
        let bytes = Command::InvalidateAndInitialize.encode();
        assert_eq!(bytes.len(), 102);
        assert!(bytes[..100].iter().all(|&b| b == 0));
        assert_eq!(&bytes[100..], [0x1B, 0x40]);
    }

    #[test]
    fn nfr_13_control_codes_ref_2_1() {
        assert_eq!(Command::RasterMode.encode(), [0x1B, 0x69, 0x61, 0x01]);
        assert_eq!(
            Command::AutoStatusNotification(true).encode(),
            [0x1B, 0x69, 0x21, 0x00]
        );
        assert_eq!(
            Command::VariousMode(MODE_AUTO_CUT).encode(),
            [0x1B, 0x69, 0x4D, 0x40]
        );
        assert_eq!(Command::Margin(14).encode(), [0x1B, 0x69, 0x64, 0x0E, 0x00]);
        assert_eq!(
            Command::Margin(900).encode(),
            [0x1B, 0x69, 0x64, 0x84, 0x03]
        );
        assert_eq!(
            Command::Compression(Compression::Tiff).encode(),
            [0x4D, 0x02]
        );
        assert_eq!(Command::Print.encode(), [0x0C]);
        assert_eq!(Command::PrintWithFeed.encode(), [0x1A]);
    }

    #[test]
    fn fr_prn_01_raster_line_with_and_without_packbits() {
        let line = [0xAA; 16];
        let packed = Command::raster_line(&line, true).encode();
        assert_eq!(&packed[..4], [0x47, 0x11, 0x00, 0x0F]);
        assert_eq!(packed.len(), 20);
        let plain = Command::raster_line(&line, false).encode();
        assert_eq!(&plain[..3], [0x47, 0x10, 0x00]);
        assert_eq!(plain.len(), 19);
    }

    #[test]
    fn fr_prn_08_compressed_raster_lines() {
        assert_eq!(Command::compressed_raster_line(&[0; 16]).encode(), [0x5A]);
        for line in [[0; 16], [1; 16]] {
            assert!(is_raster_line(
                &Command::compressed_raster_line(&line).encode()
            ));
            assert!(is_raster_line(&Command::raster_line(&line, true).encode()));
        }
        assert!(!is_raster_line(
            &Command::Compression(Compression::Tiff).encode()
        ));
        // Ref. 4 "M" example, shortened to one line.
        let mut line = vec![0x00; 8];
        line.extend([0x22, 0x22, 0x23, 0xBA, 0xBF, 0xA2, 0x22, 0x2B]);
        assert_eq!(
            Command::compressed_raster_line(&line).encode(),
            [
                0x47, 0x0B, 0x00, 0xF9, 0x00, 0xFF, 0x22, 0x05, 0x23, 0xBA, 0xBF, 0xA2, 0x22, 0x2B
            ]
        );
        let mixed: Vec<u8> = (1..=16).collect();
        assert_eq!(
            Command::compressed_raster_line(&mixed).encode(),
            Command::raster_line(&mixed, true).encode()
        );
    }

    #[test]
    fn e11_d460bt_commands() {
        assert_eq!(Command::D460btChain.encode().len(), 5);
        assert_eq!(
            Command::D460btMagic.encode(),
            [0x1B, 0x69, 0x64, 0x01, 0x00, 0x4D, 0x00]
        );
    }

    #[test]
    fn nfr_14_annotation() {
        assert_eq!(
            annotate_write(&Command::RasterMode.encode()),
            ["1B 69 61 01   ESC i a  switch to raster mode   (Ref. 4 \"ESC i a\")"]
        );
        let init = annotate_write(&Command::InvalidateAndInitialize.encode());
        assert_eq!(init.len(), 2);
        assert!(init[0].starts_with("00 × 100"));
        assert_eq!(annotate_write(&Command::D460btChain.encode()).len(), 1);
        let mut two = Command::Compression(Compression::Tiff).encode();
        two.extend(Command::PrintWithFeed.encode());
        assert_eq!(annotate_write(&two).len(), 2);
        assert!(annotate_write(&[0x99]).first().unwrap().contains("unknown"));
    }
}
