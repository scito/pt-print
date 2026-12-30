// SPDX-License-Identifier: GPL-3.0-only
//! What the user should see: events, their receiver and the lines of `--debug` (NFR-14).

use pt_print_protocol::session::Observer;
use pt_print_protocol::{Status, TransportError};
use pt_print_render::RenderEvent;

use super::connect::ConnectedPrinter;
use crate::preview::{LabelLengths, LongLabel};
use crate::records::RecordPlace;

/// Something the user should see, in the order it happens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// From rendering (font size, font file, font config warning).
    Render(RenderEvent),
    /// `<Name> found on USB bus <b>, device <d>, serial <s>` (FR-USB-01, FR-EXT-02).
    Found(ConnectedPrinter),
    /// `connecting to <MAC> on channel <n>` (FR-BT-01).
    Connecting {
        /// MAC address.
        address: String,
        /// RFCOMM channel.
        channel: u32,
    },
    /// `connecting to <port>` (FR-PLT-02).
    ConnectingPort(String),
    /// `found printer on channel <n>`: the channel search found the printer (FR-BT-03).
    FoundChannel(u32),
    /// `--model` other than PT-P710BT over Bluetooth (FR-BT-02).
    UntestedBluetoothModel(&'static str),
    /// Invalidate + initialize could not be sent (FR-USB-02); the job goes on.
    InitFailed(TransportError),
    /// The tape width of the status is not in the tape table (FR-USB-03); width 0 px.
    UnknownTapeWidth(u8),
    /// The printer's resolution is neither 180 nor 360 dpi (FR-USB-03); width 0 px.
    UnsupportedDpi(u16),
    /// `--margin` given for a model without reference (FR-PRN-05).
    MarginIgnored(&'static str),
    /// `--compress` given for a model without reference (FR-PRN-08).
    CompressIgnored(&'static str),
    /// `--halfcut` given for a model without half cutter (FR-PRN-09).
    HalfCutIgnored(&'static str),
    /// `--full-width` given for a model without a Brother reference (FR-OUT-08).
    FullWidthIgnored(&'static str),
    /// `--full-width` with a tape whose width in dots is not known, or heat shrink tube
    /// (FR-OUT-08).
    FullWidthUnknownTape,
    /// `--compensate-cut` given for a model not known to lose a raster line (FR-PRN-10).
    CompensateCutIgnored(&'static str),
    /// `--high-resolution` given for a model without high resolution (FR-PRN-07).
    HighResolutionIgnored(&'static str),
    /// `--high-resolution` on a model that prints it on laminated tape only, with other tape
    /// (FR-PRN-07).
    HighResolutionNeedsLaminated(&'static str),
    /// The length of each label and the note on the minimum length before printing, as with the
    /// preview (Q-98); not with `--preview`, which shows them already.
    LabelLengths(LabelLengths),
    /// `-w`, `-L` without `--preview`: a label longer than a printer prints (FR-PRN-06).
    LongerThanMaximum(LongLabel),
    /// `image size (Wpx x Hpx)` before each page (FR-PRN-02).
    ImageSize {
        /// Label length.
        length: u32,
        /// Image height.
        height: u32,
    },
    /// `--debug`: head width and offset of the image (E4).
    Offset {
        /// Pins of the head.
        max_px: u16,
        /// Bit position of the lowest pixel.
        offset: i64,
    },
    /// `--debug`: an annotated command line or status (NFR-14 decoder).
    Wire(String),
    /// `-v`: a label of a series or a copy is printed, or sent where the program does not wait
    /// for the printer (FR-EXT-19).
    LabelDone {
        /// Which label.
        label: DoneLabel,
        /// Whether the printer reported it printed; otherwise it was sent.
        printed: bool,
    },
}

/// The label of [`Event::LabelDone`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DoneLabel {
    /// A record of `--sequence` or `--data`, with the copy if there are several.
    Record(RecordPlace),
    /// Copies of a label that is no series: one, or those of a strip printed as one page
    /// (Q-243).
    Copies {
        /// Number of the first copy, from 1.
        first: u32,
        /// Number of the last copy.
        last: u32,
        /// How many there are.
        of: u32,
    },
}

/// Receives [`Event`]s.
pub trait Reporter {
    /// One event.
    fn report(&mut self, event: Event);
}

impl Reporter for Vec<Event> {
    fn report(&mut self, event: Event) {
        self.push(event);
    }
}

/// A session that collects its lines for `--debug`.
pub(super) type Session<'a> = pt_print_protocol::Session<'a, DebugSink>;

/// Passes on the lines of `--debug` so far.
pub(super) fn flush(session: &mut Session<'_>, reporter: &mut dyn Reporter) {
    for line in std::mem::take(&mut session.observer().lines) {
        reporter.report(Event::Wire(line));
    }
}

/// Collects annotated commands and statuses for `--debug` (NFR-14 decoder, Q-59).
#[derive(Debug, Default)]
pub(super) struct DebugSink {
    pub(super) enabled: bool,
    lines: Vec<String>,
}

impl DebugSink {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            lines: Vec::new(),
        }
    }
}

impl Observer for DebugSink {
    fn sent(&mut self, bytes: &[u8]) {
        if self.enabled && !pt_print_protocol::command::is_raster_line(bytes) {
            self.lines
                .extend(pt_print_protocol::command::annotate_write(bytes));
        }
    }

    fn received(&mut self, status: &Status) {
        if self.enabled {
            self.lines
                .push(pt_print_protocol::command::annotate_read(status.raw()));
        }
    }

    fn discarded(&mut self, bytes: &[u8]) {
        if self.enabled {
            self.lines.push(format!(
                "dropped: {}",
                pt_print_protocol::command::annotate_read(bytes)
            ));
        }
    }
}
