//! Status reply of 32 bytes (spec appendix C, Ref. 4 "ESC i S").
//!
//! M1 provides the layout and a parser of the raw fields; the evaluation (FA-STS-01: error texts,
//! status types, phases) follows with the print session in M3/M5.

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

/// Status types (byte 18, FA-STS-01).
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

/// Error bits (bytes 8 and 9, FA-STS-01).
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

/// Why bytes are not a valid status reply (FA-USB-03).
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
    /// Parses a reply: 32 bytes, byte 0 = `0x80`, byte 1 = `0x20` (FA-USB-03).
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fa_usb_03_rejects_wrong_length_and_header() {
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
}
