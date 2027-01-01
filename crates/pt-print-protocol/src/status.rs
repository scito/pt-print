// SPDX-License-Identifier: GPL-3.0-only
//! Status reply of 32 bytes (spec appendix C, Ref. 4 "ESC i S") and its evaluation (FR-STS-01,
//! texts of spec appendix D).

use std::fmt::Write as _;

use crate::tape::is_heat_shrink;

/// Length of a status reply.
pub const STATUS_LEN: usize = 32;

/// Byte offsets within the status reply (spec appendix C).
pub mod offset {
    /// Print head mark, always `0x80`.
    pub const HEAD_MARK: usize = 0;
    /// Size, always `0x20`.
    pub const SIZE: usize = 1;
    /// Brother code `B`.
    pub const BROTHER_CODE: usize = 2;
    /// Series code.
    pub const SERIES_CODE: usize = 3;
    /// Model code.
    pub const MODEL: usize = 4;
    /// Country code.
    pub const COUNTRY: usize = 5;
    /// Error information 1 (low byte of the error word).
    pub const ERROR_1: usize = 8;
    /// Error information 2 (high byte of the error word).
    pub const ERROR_2: usize = 9;
    /// Media width in mm.
    pub const MEDIA_WIDTH: usize = 10;
    /// Media type.
    pub const MEDIA_TYPE: usize = 11;
    /// Mode.
    pub const MODE: usize = 15;
    /// Media length.
    pub const MEDIA_LENGTH: usize = 17;
    /// Status type.
    pub const STATUS_TYPE: usize = 18;
    /// Phase type.
    pub const PHASE_TYPE: usize = 19;
    /// Phase number, high byte.
    pub const PHASE_NUMBER_HIGH: usize = 20;
    /// Phase number, low byte.
    pub const PHASE_NUMBER_LOW: usize = 21;
    /// Notification number.
    pub const NOTIFICATION: usize = 22;
    /// Tape colour.
    pub const TAPE_COLOR: usize = 24;
    /// Text colour.
    pub const TEXT_COLOR: usize = 25;
}

/// Constant field values (Ref. 4 "ESC i S").
pub mod value {
    /// Print head mark.
    pub const HEAD_MARK: u8 = 0x80;
    /// Size of the reply.
    pub const SIZE: u8 = 0x20;
    /// Brother code (`B`).
    pub const BROTHER_CODE: u8 = 0x42;
    /// Series code.
    pub const SERIES_CODE: u8 = 0x30;
    /// Model code of the PT-P710BT.
    pub const MODEL_PT_P710BT: u8 = 0x76;
    /// Model code of the PT-E550W.
    pub const MODEL_PT_E550W: u8 = 0x66;
    /// Model code of the PT-P750W.
    pub const MODEL_PT_P750W: u8 = 0x68;
}

/// Status types (byte 18, FR-STS-01).
pub mod status_type {
    /// Reply to a status request.
    pub const REPLY: u8 = 0x00;
    /// Printing completed.
    pub const PRINTING_COMPLETED: u8 = 0x01;
    /// Error occurred.
    pub const ERROR: u8 = 0x02;
    /// Turned off.
    pub const TURNED_OFF: u8 = 0x04;
    /// Notification.
    pub const NOTIFICATION: u8 = 0x05;
    /// Phase change.
    pub const PHASE_CHANGE: u8 = 0x06;
}

/// Error bits (bytes 8 and 9, FR-STS-01).
pub mod error_bit {
    /// Byte 8: no media.
    pub const NO_MEDIA: u16 = 0x0001;
    /// Byte 8: cutter jam.
    pub const CUTTER_JAM: u16 = 0x0004;
    /// Byte 8: weak batteries.
    pub const WEAK_BATTERIES: u16 = 0x0008;
    /// Byte 8: high-voltage adapter.
    pub const HIGH_VOLTAGE_ADAPTER: u16 = 0x0040;
    /// Byte 9: wrong media.
    pub const WRONG_MEDIA: u16 = 0x0100;
    /// Byte 9: cover open.
    pub const COVER_OPEN: u16 = 0x1000;
    /// Byte 9: overheating.
    pub const OVERHEATING: u16 = 0x2000;
}

/// Phase types (byte 19).
pub mod phase_type {
    /// Editing state (receiving, feeding).
    pub const EDITING: u8 = 0x00;
    /// Printing state.
    pub const PRINTING: u8 = 0x01;
}

/// Phase numbers (bytes 20–21).
pub mod phase {
    /// Editing: ready to receive.
    pub const RECEIVING: u16 = 0x0000;
    /// Editing: feeding.
    pub const FEED: u16 = 0x0001;
    /// Printing: printing.
    pub const PRINTING: u16 = 0x0000;
    /// Printing: cover open while receiving.
    pub const COVER_OPEN_WHILE_RECEIVING: u16 = 0x0014;
}

/// Notification numbers (byte 22).
pub mod notification {
    /// Cover open.
    pub const COVER_OPEN: u8 = 0x01;
    /// Cover closed.
    pub const COVER_CLOSED: u8 = 0x02;
}

/// A syntactically valid status reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    raw: [u8; STATUS_LEN],
}

/// Why bytes are not a valid status reply (FR-USB-03).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StatusError {
    /// The reply has the wrong length.
    #[error("read error: got {0} instead of 32 bytes")]
    WrongLength(usize),
    /// Bytes 0 and 1 are not `80 20`.
    #[error("invalid status header")]
    InvalidHeader,
}

impl Status {
    /// Parses a reply: 32 bytes, byte 0 = `0x80`, byte 1 = `0x20` (FR-USB-03).
    ///
    /// # Errors
    /// [`StatusError`] for a wrong length or header.
    pub fn parse(bytes: &[u8]) -> Result<Self, StatusError> {
        let raw: [u8; STATUS_LEN] = bytes
            .try_into()
            .map_err(|_| StatusError::WrongLength(bytes.len()))?;
        if raw[offset::HEAD_MARK] != value::HEAD_MARK || raw[offset::SIZE] != value::SIZE {
            return Err(StatusError::InvalidHeader);
        }
        Ok(Self { raw })
    }

    /// The raw 32 bytes.
    pub fn raw(&self) -> &[u8; STATUS_LEN] {
        &self.raw
    }

    /// Model code (byte 4).
    pub fn model(&self) -> u8 {
        self.raw[offset::MODEL]
    }

    /// Error word: byte 8 low, byte 9 high.
    pub fn errors(&self) -> u16 {
        u16::from_le_bytes([self.raw[offset::ERROR_1], self.raw[offset::ERROR_2]])
    }

    /// Media width in mm (byte 10).
    pub fn media_width_mm(&self) -> u8 {
        self.raw[offset::MEDIA_WIDTH]
    }

    /// Media type (byte 11).
    pub fn media_type(&self) -> u8 {
        self.raw[offset::MEDIA_TYPE]
    }

    /// Status type (byte 18).
    pub fn status_type(&self) -> u8 {
        self.raw[offset::STATUS_TYPE]
    }

    /// Phase type (byte 19).
    pub fn phase_type(&self) -> u8 {
        self.raw[offset::PHASE_TYPE]
    }

    /// Phase number (bytes 20–21, high byte first).
    pub fn phase(&self) -> u16 {
        u16::from_be_bytes([
            self.raw[offset::PHASE_NUMBER_HIGH],
            self.raw[offset::PHASE_NUMBER_LOW],
        ])
    }

    /// Notification number (byte 22).
    pub fn notification(&self) -> u8 {
        self.raw[offset::NOTIFICATION]
    }

    /// Tape colour (byte 24).
    pub fn tape_color(&self) -> u8 {
        self.raw[offset::TAPE_COLOR]
    }

    /// Text colour (byte 25).
    pub fn text_color(&self) -> u8 {
        self.raw[offset::TEXT_COLOR]
    }
}

/// Why a status ends a job (FR-STS-01).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StopReason {
    /// Status type `02` or error bits: the text of the first error bit.
    #[error("{0}")]
    Reported(String),
    /// Status type `04`.
    #[error("printer turned off")]
    TurnedOff,
    /// Unknown status type.
    #[error("invalid status type 0x{0:02x}")]
    InvalidType(u8),
}

/// What a status reply means (FR-STS-01, Ref. 4 "ESC i S" table (5)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusKind {
    /// `00`: reply to a status request.
    Reply,
    /// `01`: printing completed.
    PrintingCompleted,
    /// `02`: error occurred; the text of the first error bit.
    Error(String),
    /// `04`: turned off.
    TurnedOff,
    /// `05`: notification (byte 22).
    Notification(u8),
    /// `06`: phase change (bytes 19–21).
    PhaseChange {
        /// Phase type (byte 19).
        phase_type: u8,
        /// Phase number (bytes 20–21).
        phase: u16,
    },
    /// Any other status type.
    Invalid(u8),
}

/// All error bits with a text.
fn known_errors() -> u16 {
    ERROR_TEXTS.iter().fold(0, |all, (bit, ..)| all | bit)
}

/// Error bits with name and message, in the order they are checked (FR-STS-01): first byte 8,
/// then byte 9.
const ERROR_TEXTS: &[(u16, &str, &str)] = &[
    // The PT-P710BT reports an open cover with this bit (Q-151), sometimes until it is
    // switched off and on (Q-233).
    (
        error_bit::NO_MEDIA,
        "no media",
        "no media (no tape or cover open); close the cover, and if the error remains, switch the printer off and on",
    ),
    (error_bit::CUTTER_JAM, "cutter jam", "cutter jam"),
    (
        error_bit::WEAK_BATTERIES,
        "weak batteries",
        "weak batteries",
    ),
    (
        error_bit::HIGH_VOLTAGE_ADAPTER,
        "high-voltage adapter",
        "high-voltage adapter",
    ),
    (
        error_bit::WRONG_MEDIA,
        "wrong media",
        "wrong media: the tape in the printer does not match the print job; switch the printer off and on, check the tape and print again",
    ),
    (error_bit::COVER_OPEN, "cover open", "cover open"),
    (error_bit::OVERHEATING, "overheating", "overheating"),
];

/// Short names of all error bits set in `errors`, in bit order; bits the reference does not
/// define as `unknown 0x<hhhh>` (FR-INF-01, Q-95). Empty if no bit is set.
pub fn error_names(errors: u16) -> Vec<String> {
    let mut names: Vec<String> = ERROR_TEXTS
        .iter()
        .filter(|(bit, ..)| errors & bit != 0)
        .map(|(_, name, _)| (*name).to_owned())
        .collect();
    let known = known_errors();
    if errors & !known != 0 {
        names.push(format!("unknown 0x{:04x}", errors & !known));
    }
    names
}

/// Text of the first error bit set in `errors`, or `unknown printer error 0x<hhhh>`
/// (FR-STS-01). `None` if no bit is set.
pub fn error_text(errors: u16) -> Option<String> {
    if errors == 0 {
        return None;
    }
    Some(
        ERROR_TEXTS
            .iter()
            .find(|(bit, ..)| errors & bit != 0)
            .map_or_else(
                || format!("unknown printer error 0x{errors:04x}"),
                |(.., text)| (*text).to_owned(),
            ),
    )
}

/// Media type "Laminated tape" (Ref. 4 "ESC i S", media type (4); status byte 11; FR-PRN-07).
pub const MEDIA_TYPE_LAMINATED: u8 = 0x01;

/// Name of a media type (spec appendix D).
pub fn media_type_name(value: u8) -> &'static str {
    match value {
        0x00 => "No media",
        0x01 => "Laminated tape",
        0x03 => "Non-laminated tape",
        0x04 => "Fabric tape",
        _ if is_heat_shrink(value) => "Heat-shrink tube",
        0x13 => "Flexi tape",
        0x14 => "Flexible ID tape",
        0x15 => "Satin tape",
        0xff => "Incompatible tape",
        _ => "unknown",
    }
}

/// How a status names a color (spec appendix D).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorName {
    /// The name in the table of the appendix.
    pub name: &'static str,
    /// Only the color, for texts such as `black on white`; `None` if the value is no color.
    pub plain: Option<&'static str>,
}

impl ColorName {
    const fn color(name: &'static str, plain: &'static str) -> Self {
        Self {
            name,
            plain: Some(plain),
        }
    }

    const fn other(name: &'static str) -> Self {
        Self { name, plain: None }
    }
}

/// The tape color (spec appendix D).
pub fn tape_color(value: u8) -> ColorName {
    match value {
        0x01 => ColorName::color("White", "white"),
        0x02 => ColorName::other("Other"),
        0x03 | 0x09 => ColorName::color("Clear", "clear"),
        0x04 => ColorName::color("Red", "red"),
        0x05 | 0x62 => ColorName::color("Blue", "blue"),
        0x06 | 0x60 => ColorName::color("Yellow", "yellow"),
        0x07 => ColorName::color("Green", "green"),
        0x08 => ColorName::color("Black", "black"),
        0x20 => ColorName::color("Matte White", "matte white"),
        0x21 => ColorName::color("Matte Clear", "matte clear"),
        0x22 => ColorName::color("Matte Silver", "matte silver"),
        0x23 => ColorName::color("Satin Gold", "satin gold"),
        0x24 => ColorName::color("Satin Silver", "satin silver"),
        0x30 => ColorName::color("Blue (TZe-5[345]5)", "blue"),
        0x31 => ColorName::color("Red (TZe-435)", "red"),
        0x40 => ColorName::color("Fluorescent Orange", "fluorescent orange"),
        0x41 => ColorName::color("Fluorescent Yellow", "fluorescent yellow"),
        0x50 => ColorName::color("Berry Pink (TZe-MQP35)", "berry pink"),
        0x51 => ColorName::color("Light Gray (TZe-MQL35)", "light gray"),
        0x52 => ColorName::color("Lime Green (TZe-MQG35)", "lime green"),
        0x61 => ColorName::color("Pink", "pink"),
        0x70 => ColorName::other("Heat-shrink Tube"),
        0x71 => ColorName::color("Heat-shrink Tube white", "white"),
        0x90 => ColorName::color("White(Flex. ID)", "white"),
        0x91 => ColorName::color("Yellow(Flex. ID)", "yellow"),
        0xf0 => ColorName::other("Cleaning"),
        0xf1 => ColorName::other("Stencil"),
        0xff => ColorName::other("Incompatible"),
        _ => ColorName::other("unknown"),
    }
}

/// The text color (spec appendix D).
pub fn text_color(value: u8) -> ColorName {
    match value {
        0x01 => ColorName::color("White", "white"),
        0x02 => ColorName::other("Other"),
        0x04 => ColorName::color("Red", "red"),
        0x05 => ColorName::color("Blue", "blue"),
        0x08 => ColorName::color("Black", "black"),
        0x0a => ColorName::color("Gold", "gold"),
        0x62 => ColorName::color("Blue(F)", "blue"),
        0xf0 => ColorName::other("Cleaning"),
        0xf1 => ColorName::other("Stencil"),
        0xff => ColorName::other("Incompatible"),
        _ => ColorName::other("unknown"),
    }
}

/// Text of a phase (Ref. 4 "ESC i S" table (6)).
pub fn phase_name(phase_type: u8, phase: u16) -> String {
    match (phase_type, phase) {
        (phase_type::EDITING, phase::RECEIVING) => "receiving".to_owned(),
        (phase_type::EDITING, phase::FEED) => "feeding".to_owned(),
        (phase_type::PRINTING, phase::PRINTING) => "printing".to_owned(),
        (phase_type::PRINTING, phase::COVER_OPEN_WHILE_RECEIVING) => {
            "cover open while receiving".to_owned()
        }
        _ => format!("phase {phase_type:02x}/{phase:04x}"),
    }
}

/// Text of a notification (Ref. 4 "ESC i S" table (7)).
pub fn notification_name(value: u8) -> String {
    match value {
        notification::COVER_OPEN => "cover open".to_owned(),
        notification::COVER_CLOSED => "cover closed".to_owned(),
        _ => format!("notification 0x{value:02x}"),
    }
}

impl Status {
    /// Meaning of the status type (FR-STS-01).
    pub fn kind(&self) -> StatusKind {
        match self.status_type() {
            status_type::REPLY => StatusKind::Reply,
            status_type::PRINTING_COMPLETED => StatusKind::PrintingCompleted,
            status_type::ERROR => StatusKind::Error(
                error_text(self.errors())
                    .unwrap_or_else(|| "unknown printer error 0x0000".to_owned()),
            ),
            status_type::TURNED_OFF => StatusKind::TurnedOff,
            status_type::NOTIFICATION => StatusKind::Notification(self.notification()),
            status_type::PHASE_CHANGE => StatusKind::PhaseChange {
                phase_type: self.phase_type(),
                phase: self.phase(),
            },
            other => StatusKind::Invalid(other),
        }
    }

    /// The status type, if it does not end the job (FR-STS-01).
    ///
    /// # Errors
    /// [`StopReason`] for an error, a printer turned off and an unknown status type.
    pub fn check(&self) -> Result<StatusKind, StopReason> {
        match self.kind() {
            StatusKind::Error(text) => Err(StopReason::Reported(text)),
            StatusKind::TurnedOff => Err(StopReason::TurnedOff),
            StatusKind::Invalid(value) => Err(StopReason::InvalidType(value)),
            kind @ (StatusKind::Reply
            | StatusKind::PrintingCompleted
            | StatusKind::Notification(_)
            | StatusKind::PhaseChange { .. }) => Ok(kind),
        }
    }

    /// The error that a status between two pages reports: an error or a printer turned off, and the
    /// known error bits of any other message (Ref. 4 "ESC i S"; Q-56). None for an unknown status
    /// type, and for other bits: "printer in use" and "buffer full" (Ref-E5 4 "ESC i S") only say
    /// that the page before is still printing.
    pub fn reported_error(&self) -> Option<StopReason> {
        match self.kind() {
            StatusKind::Invalid(_) => None,
            StatusKind::Error(text) => Some(StopReason::Reported(text)),
            StatusKind::TurnedOff => Some(StopReason::TurnedOff),
            StatusKind::Reply
            | StatusKind::PrintingCompleted
            | StatusKind::Notification(_)
            | StatusKind::PhaseChange { .. } => {
                error_text(self.errors() & known_errors()).map(StopReason::Reported)
            }
        }
    }

    /// One-line description for `--debug` and snapshots.
    pub fn summary(&self) -> String {
        let kind = match self.kind() {
            StatusKind::Reply => "reply".to_owned(),
            StatusKind::PrintingCompleted => "printing completed".to_owned(),
            StatusKind::Error(text) => format!("error: {text}"),
            StatusKind::TurnedOff => "turned off".to_owned(),
            StatusKind::Notification(value) => {
                format!("notification: {}", notification_name(value))
            }
            StatusKind::PhaseChange { phase_type, phase } => {
                format!("phase change: {}", phase_name(phase_type, phase))
            }
            StatusKind::Invalid(value) => format!("invalid status type 0x{value:02x}"),
        };
        format!(
            "status: {kind}, {} mm, media 0x{:02x}, errors 0x{:04x}",
            self.media_width_mm(),
            self.media_type(),
            self.errors()
        )
    }
}

/// Raw status bytes, 16 per line as `0x%02x` (FR-INF-01 with `--debug`, C `ptouch_rawstatus`).
pub fn raw_dump(bytes: &[u8]) -> String {
    let mut text = String::new();
    for (index, byte) in bytes.iter().enumerate() {
        let _ = write!(text, "0x{byte:02x} ");
        if (index + 1) % 16 == 0 {
            text.push('\n');
        }
    }
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_usb_03_rejects_wrong_length_and_header() {
        assert_eq!(
            Status::parse(&[0x80; 16]),
            Err(StatusError::WrongLength(16))
        );
        let mut bytes = [0u8; 32];
        assert_eq!(Status::parse(&bytes), Err(StatusError::InvalidHeader));
        bytes[0] = 0x80;
        bytes[1] = 0x20;
        assert!(Status::parse(&bytes).is_ok());
    }

    #[test]
    fn fields_follow_appendix_c() {
        let mut bytes = [0u8; 32];
        bytes[0] = 0x80;
        bytes[1] = 0x20;
        bytes[4] = 0x76;
        bytes[8] = 0x01;
        bytes[9] = 0x10;
        bytes[10] = 12;
        bytes[11] = 0x01;
        bytes[18] = 0x06;
        bytes[19] = 0x01;
        bytes[21] = 0x14;
        bytes[22] = 0x02;
        bytes[24] = 0x03;
        bytes[25] = 0x08;
        let status = Status::parse(&bytes).unwrap();
        assert_eq!(status.model(), 0x76);
        assert_eq!(status.errors(), error_bit::NO_MEDIA | error_bit::COVER_OPEN);
        assert_eq!(status.media_width_mm(), 12);
        assert_eq!(status.media_type(), 0x01);
        assert_eq!(status.status_type(), status_type::PHASE_CHANGE);
        assert_eq!(status.phase_type(), phase_type::PRINTING);
        assert_eq!(status.phase(), phase::COVER_OPEN_WHILE_RECEIVING);
        assert_eq!(status.notification(), notification::COVER_CLOSED);
        assert_eq!((status.tape_color(), status.text_color()), (0x03, 0x08));
    }

    #[test]
    fn q_95_error_names() {
        assert_eq!(error_names(0).len(), 0);
        assert_eq!(error_names(error_bit::WEAK_BATTERIES), ["weak batteries"]);
        assert_eq!(
            error_names(error_bit::COVER_OPEN | error_bit::NO_MEDIA | error_bit::WRONG_MEDIA),
            ["no media", "wrong media", "cover open"]
        );
        assert_eq!(
            error_names(error_bit::CUTTER_JAM | 0x0082),
            ["cutter jam", "unknown 0x0082"]
        );
    }

    #[test]
    fn fr_sts_01_error_texts() {
        assert_eq!(error_text(0), None);
        assert_eq!(
            error_text(error_bit::NO_MEDIA | error_bit::COVER_OPEN).unwrap(),
            "no media (no tape or cover open); close the cover, and if the error remains, switch the printer off and on"
        );
        assert_eq!(error_text(error_bit::COVER_OPEN).unwrap(), "cover open");
        assert!(
            error_text(error_bit::WRONG_MEDIA)
                .unwrap()
                .starts_with("wrong media: ")
        );
        assert_eq!(error_text(0x0002).unwrap(), "unknown printer error 0x0002");
    }

    fn status_with(index: usize, value: u8) -> Status {
        let mut bytes = [0u8; 32];
        bytes[0] = 0x80;
        bytes[1] = 0x20;
        bytes[index] = value;
        Status::parse(&bytes).unwrap()
    }

    #[test]
    fn fr_sts_01_status_types() {
        assert_eq!(status_with(18, 0x00).kind(), StatusKind::Reply);
        assert_eq!(status_with(18, 0x01).kind(), StatusKind::PrintingCompleted);
        assert_eq!(
            status_with(18, 0x02).kind(),
            StatusKind::Error("unknown printer error 0x0000".into())
        );
        assert_eq!(status_with(18, 0x04).kind(), StatusKind::TurnedOff);
        assert_eq!(status_with(18, 0x05).kind(), StatusKind::Notification(0));
        assert!(matches!(
            status_with(18, 0x06).kind(),
            StatusKind::PhaseChange { .. }
        ));
        assert_eq!(status_with(18, 0x03).kind(), StatusKind::Invalid(0x03));
    }

    #[test]
    fn fr_inf_01_appendix_d_texts() {
        assert_eq!(media_type_name(0x01), "Laminated tape");
        assert_eq!(media_type_name(0x42), "unknown");
        assert_eq!(tape_color(0x01).name, "White");
        assert_eq!(tape_color(0x30).name, "Blue (TZe-5[345]5)");
        assert_eq!(text_color(0x08).name, "Black");
        assert_eq!(text_color(0x03).name, "unknown");
    }

    /// The plain color is the name without the number of the tape and its kind.
    #[test]
    fn fr_prv_01_plain_colors() {
        let no_color = [
            "Other",
            "Heat-shrink Tube",
            "Cleaning",
            "Stencil",
            "Incompatible",
            "unknown",
        ];
        for color in (0..=u8::MAX).flat_map(|value| [tape_color(value), text_color(value)]) {
            let name = color.name.split('(').next().unwrap().trim();
            let plain = name.strip_prefix("Heat-shrink Tube ").unwrap_or(name);
            let expected = (!no_color.contains(&name)).then(|| plain.to_lowercase());
            assert_eq!(color.plain, expected.as_deref(), "{}", color.name);
        }
    }

    #[test]
    fn fr_inf_01_raw_dump() {
        let dump = raw_dump(&[0xab; 32]);
        // like the C version: 2 lines of 16 bytes and an empty line
        assert_eq!(dump.lines().count(), 3);
        assert!(dump.ends_with(" \n\n"));
        assert!(dump.starts_with("0xab 0xab "));
    }

    #[test]
    fn fr_sts_01_check() {
        let check = |status_type| status_with(18, status_type).check();
        for status_type in [0x00, 0x01, 0x05, 0x06] {
            assert_eq!(check(status_type), Ok(status_with(18, status_type).kind()));
        }
        for (status_type, error) in [
            (0x02, "unknown printer error 0x0000"),
            (0x04, "printer turned off"),
            (0x07, "invalid status type 0x07"),
        ] {
            assert_eq!(check(status_type).unwrap_err().to_string(), error);
        }
    }
}
