// SPDX-License-Identifier: GPL-3.0-only
//! Status fixtures and scenario helpers for tests (NFR-14, feature `testing`).
//!
//! ```
//! use pt_print_protocol::testing::{fixtures, StatusBuilder};
//! use pt_print_protocol::Status;
//!
//! let ready = fixtures::ready(12);
//! assert_eq!(Status::parse(&ready).unwrap().media_width_mm(), 12);
//! let custom = StatusBuilder::ready().media_width_mm(24).tape_color(0x01).build();
//! assert_eq!(custom[24], 0x01);
//! ```

use pt_print_transport::mock::{Exchange, MockTransport};

use crate::status::{
    STATUS_LEN, error_bit, notification, offset, phase, phase_type, status_type, value,
};

/// Status request `ESC i S` (Ref. 4 "ESC i S"); trigger for scripted status replies.
pub const STATUS_REQUEST: &[u8] = &[0x1b, 0x69, 0x53];

/// Print command with feeding (Ref. 4 "Control-Z"); trigger for the replies after a page.
pub const PRINT_WITH_FEED: &[u8] = &[0x1a];

/// Media type "laminated tape" (spec appendix D).
pub const MEDIA_LAMINATED: u8 = 0x01;
/// Tape colour "white" (spec appendix D).
pub const TAPE_WHITE: u8 = 0x01;
/// Text colour "black" (spec appendix D).
pub const TEXT_BLACK: u8 = 0x08;

/// Builds a 32-byte status reply field by field (spec appendix C, Ref. 4 "ESC i S").
#[derive(Debug, Clone, Copy)]
pub struct StatusBuilder {
    raw: [u8; STATUS_LEN],
}

impl StatusBuilder {
    /// A reply to a status request from a ready PT-P710BT with 12 mm white laminated tape and
    /// black text.
    pub fn ready() -> Self {
        let mut raw = [0u8; STATUS_LEN];
        raw[offset::HEAD_MARK] = value::HEAD_MARK;
        raw[offset::SIZE] = value::SIZE;
        raw[offset::BROTHER_CODE] = value::BROTHER_CODE;
        raw[offset::SERIES_CODE] = value::SERIES_CODE;
        raw[offset::MODEL] = value::MODEL_PT_P710BT;
        raw[offset::COUNTRY] = 0x30;
        raw[offset::MEDIA_WIDTH] = 12;
        raw[offset::MEDIA_TYPE] = MEDIA_LAMINATED;
        raw[offset::STATUS_TYPE] = status_type::REPLY;
        raw[offset::TAPE_COLOR] = TAPE_WHITE;
        raw[offset::TEXT_COLOR] = TEXT_BLACK;
        Self { raw }
    }

    /// Sets any byte.
    #[must_use]
    pub fn byte(mut self, index: usize, value: u8) -> Self {
        self.raw[index] = value;
        self
    }

    /// Model code (byte 4).
    #[must_use]
    pub fn model(self, model: u8) -> Self {
        self.byte(offset::MODEL, model)
    }

    /// Media width in mm (byte 10).
    #[must_use]
    pub fn media_width_mm(self, mm: u8) -> Self {
        self.byte(offset::MEDIA_WIDTH, mm)
    }

    /// Media type (byte 11).
    #[must_use]
    pub fn media_type(self, media_type: u8) -> Self {
        self.byte(offset::MEDIA_TYPE, media_type)
    }

    /// Error word (byte 8 low, byte 9 high).
    #[must_use]
    pub fn errors(self, errors: u16) -> Self {
        let [low, high] = errors.to_le_bytes();
        self.byte(offset::ERROR_1, low).byte(offset::ERROR_2, high)
    }

    /// Status type (byte 18).
    #[must_use]
    pub fn status_type(self, status_type: u8) -> Self {
        self.byte(offset::STATUS_TYPE, status_type)
    }

    /// Phase type and number (bytes 19–21).
    #[must_use]
    pub fn phase(self, phase_type: u8, phase: u16) -> Self {
        let [high, low] = phase.to_be_bytes();
        self.byte(offset::PHASE_TYPE, phase_type)
            .byte(offset::PHASE_NUMBER_HIGH, high)
            .byte(offset::PHASE_NUMBER_LOW, low)
    }

    /// Notification number (byte 22).
    #[must_use]
    pub fn notification(self, notification: u8) -> Self {
        self.byte(offset::NOTIFICATION, notification)
    }

    /// Tape colour (byte 24).
    #[must_use]
    pub fn tape_color(self, color: u8) -> Self {
        self.byte(offset::TAPE_COLOR, color)
    }

    /// Text colour (byte 25).
    #[must_use]
    pub fn text_color(self, color: u8) -> Self {
        self.byte(offset::TEXT_COLOR, color)
    }

    /// The finished reply.
    pub fn build(self) -> Vec<u8> {
        self.raw.to_vec()
    }
}

/// Named status replies (NFR-14). All are PT-P710BT replies with 12 mm tape unless stated.
pub mod fixtures {
    use super::{StatusBuilder, error_bit, notification, phase, phase_type, status_type};

    /// Ready, reply to a status request, with the given tape width in mm.
    pub fn ready(width_mm: u8) -> Vec<u8> {
        StatusBuilder::ready().media_width_mm(width_mm).build()
    }

    /// Phase change to "printing".
    pub fn phase_printing() -> Vec<u8> {
        StatusBuilder::ready()
            .status_type(status_type::PHASE_CHANGE)
            .phase(phase_type::PRINTING, phase::PRINTING)
            .build()
    }

    /// Printing completed.
    pub fn printing_completed() -> Vec<u8> {
        StatusBuilder::ready()
            .status_type(status_type::PRINTING_COMPLETED)
            .phase(phase_type::PRINTING, phase::PRINTING)
            .build()
    }

    /// Phase change back to "ready to receive" (follows "printing completed", E22).
    pub fn phase_receiving() -> Vec<u8> {
        StatusBuilder::ready()
            .status_type(status_type::PHASE_CHANGE)
            .phase(phase_type::EDITING, phase::RECEIVING)
            .build()
    }

    /// Error status with the given error word.
    pub fn error(errors: u16) -> Vec<u8> {
        StatusBuilder::ready()
            .status_type(status_type::ERROR)
            .errors(errors)
            .build()
    }

    /// Every error bit of FR-STS-01, one fixture each.
    pub fn all_errors() -> Vec<(u16, Vec<u8>)> {
        [
            error_bit::NO_MEDIA,
            error_bit::CUTTER_JAM,
            error_bit::WEAK_BATTERIES,
            error_bit::HIGH_VOLTAGE_ADAPTER,
            error_bit::WRONG_MEDIA,
            error_bit::COVER_OPEN,
            error_bit::OVERHEATING,
        ]
        .into_iter()
        .map(|bit| (bit, error(bit)))
        .collect()
    }

    /// Notification "cover open".
    pub fn cover_opened() -> Vec<u8> {
        StatusBuilder::ready()
            .status_type(status_type::NOTIFICATION)
            .notification(notification::COVER_OPEN)
            .build()
    }

    /// Notification "cover closed".
    pub fn cover_closed() -> Vec<u8> {
        StatusBuilder::ready()
            .status_type(status_type::NOTIFICATION)
            .notification(notification::COVER_CLOSED)
            .build()
    }

    /// Printer turned off.
    pub fn turned_off() -> Vec<u8> {
        StatusBuilder::ready()
            .status_type(status_type::TURNED_OFF)
            .build()
    }

    /// A status type the specification does not know.
    pub fn unknown_status_type() -> Vec<u8> {
        StatusBuilder::ready().status_type(0x07).build()
    }

    /// 32 bytes with a wrong header.
    pub fn invalid_header() -> Vec<u8> {
        StatusBuilder::ready().byte(0, 0x00).build()
    }

    /// A 16-byte reply.
    pub fn short_16() -> Vec<u8> {
        let mut bytes = ready(12);
        bytes.truncate(16);
        bytes
    }

    /// A reply of `len` bytes (< 32).
    pub fn short(len: usize) -> Vec<u8> {
        let mut bytes = ready(12);
        bytes.truncate(len);
        bytes
    }
}

/// Scripts typical sequences on a [`MockTransport`] (NFR-14).
pub mod scenario {
    use super::{MockTransport, PRINT_WITH_FEED, STATUS_REQUEST, fixtures};

    /// The printer answers the next status request with "ready" for `width_mm`.
    pub fn status_ready(mock: &MockTransport, width_mm: u8) {
        mock.respond_after(STATUS_REQUEST, fixtures::ready(width_mm));
    }

    /// One page: ready → (page sent, ends with `1A`) → printing → printing completed → ready to
    /// receive.
    ///
    /// The trigger `1A` is searched in all bytes written after the status request, so raster
    /// data containing `1A` releases the replies early; tests of the order of commands use
    /// explicit triggers instead.
    pub fn print_one_page(mock: &MockTransport, width_mm: u8) {
        status_ready(mock, width_mm);
        mock.respond_after(PRINT_WITH_FEED, fixtures::phase_printing());
        mock.respond(fixtures::printing_completed());
        mock.respond(fixtures::phase_receiving());
    }

    /// The tape runs out while printing: ready → printing → error "no media".
    pub fn tape_runs_out(mock: &MockTransport, width_mm: u8) {
        status_ready(mock, width_mm);
        mock.respond_after(PRINT_WITH_FEED, fixtures::phase_printing());
        mock.respond(fixtures::error(crate::status::error_bit::NO_MEDIA));
    }
}

/// Annotated hexdump of everything written to and read from `mock`: one command per line with
/// name and reference section, status replies marked with `<<` (NFR-14 byte stream snapshots).
pub fn annotated(mock: &MockTransport) -> String {
    let mut text = String::new();
    for exchange in mock.transcript() {
        match exchange {
            Exchange::Write(bytes) => {
                for line in crate::command::annotate_write(&bytes) {
                    text.push_str(&line);
                    text.push('\n');
                }
            }
            Exchange::Read(bytes) => {
                text.push_str(&crate::command::annotate_read(&bytes));
                text.push('\n');
            }
        }
    }
    text
}

/// Parses a hex capture: whitespace-separated hex bytes; `#` starts a comment.
///
/// # Errors
/// The offending token if it is not a hex byte.
pub fn parse_hex_capture(text: &str) -> Result<Vec<u8>, String> {
    text.lines()
        .map(|line| line.split('#').next().unwrap_or_default())
        .flat_map(str::split_whitespace)
        .map(|token| u8::from_str_radix(token, 16).map_err(|_| token.to_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Status;

    #[test]
    fn every_fixture_has_a_valid_header_except_the_broken_ones() {
        let valid = [
            fixtures::ready(24),
            fixtures::phase_printing(),
            fixtures::printing_completed(),
            fixtures::phase_receiving(),
            fixtures::cover_opened(),
            fixtures::cover_closed(),
            fixtures::turned_off(),
            fixtures::unknown_status_type(),
        ];
        for bytes in valid {
            assert!(Status::parse(&bytes).is_ok());
        }
        assert!(Status::parse(&fixtures::invalid_header()).is_err());
        assert_eq!(fixtures::short_16().len(), 16);
        assert_eq!(fixtures::short(5).len(), 5);
    }

    #[test]
    fn fr_sts_01_error_fixtures_set_one_bit() {
        for (bit, bytes) in fixtures::all_errors() {
            let status = Status::parse(&bytes).unwrap();
            assert_eq!(status.errors(), bit);
            assert_eq!(status.status_type(), status_type::ERROR);
        }
    }

    #[test]
    fn nfr_14_builder_matches_p710bt_usb_capture() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/status/pt-p710bt-usb-ready-12mm.hex"
        );
        let captured = parse_hex_capture(&std::fs::read_to_string(path).unwrap()).unwrap();
        // Clear tape (0x03); byte 12 ("ncol") is 01 on the device, the builder leaves it at 0.
        let built = StatusBuilder::ready()
            .media_width_mm(12)
            .tape_color(0x03)
            .byte(12, 0x01);
        assert_eq!(captured, built.build());
        assert_eq!(
            Status::parse(&captured).unwrap().model(),
            value::MODEL_PT_P710BT
        );
    }

    #[test]
    fn parse_hex_with_comments() {
        assert_eq!(
            parse_hex_capture("# head\n80 20 # x\n42"),
            Ok(vec![0x80, 0x20, 0x42])
        );
        assert_eq!(parse_hex_capture("zz"), Err("zz".to_owned()));
    }

    #[test]
    fn scenario_one_page_is_strict_about_order() {
        use pt_print_transport::Transport;
        use std::time::Duration;

        let mock = MockTransport::new();
        scenario::print_one_page(&mock, 12);
        let mut transport = mock.clone();
        let mut buf = [0u8; 32];
        let timeout = Duration::from_millis(100);
        assert!(
            transport.read(&mut buf, timeout).is_err(),
            "reply before request"
        );
        transport.write(STATUS_REQUEST).unwrap();
        transport.read(&mut buf, timeout).unwrap();
        assert!(
            transport.read(&mut buf, timeout).is_err(),
            "printing before page end"
        );
        transport.write(PRINT_WITH_FEED).unwrap();
        for expected in [status_type::PHASE_CHANGE, status_type::PRINTING_COMPLETED] {
            transport.read(&mut buf, timeout).unwrap();
            assert_eq!(buf[18], expected);
        }
        transport.read(&mut buf, timeout).unwrap();
        transport.close().unwrap();
        mock.finish().unwrap();
    }
}
