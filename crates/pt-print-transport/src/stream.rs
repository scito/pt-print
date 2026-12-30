// SPDX-License-Identifier: GPL-3.0-only
//! Transports over a byte stream without packet boundaries (Bluetooth RFCOMM, FR-BT-01).
//!
//! The printer's 32-byte status replies may arrive in pieces. [`StreamTransport`] collects bytes
//! until a read buffer is full, so the protocol layer sees whole replies as over USB.

use std::io;
use std::time::Duration;

use crate::{Clock, SystemClock, Transport, TransportError};

/// Bytes read from the stream per call.
const CHUNK: usize = 64;

/// A connected byte stream.
pub trait ByteStream {
    /// Writes all bytes.
    ///
    /// # Errors
    /// [`TransportError`] if the bytes could not be written.
    fn write_all(&mut self, data: &[u8]) -> Result<(), TransportError>;

    /// Reads what is available, waiting at most `timeout`; returns 0 at the end of the stream.
    ///
    /// # Errors
    /// [`TransportError::Timeout`] if nothing arrived in time, or another [`TransportError`].
    fn read_some(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, TransportError>;

    /// Closes the stream.
    ///
    /// # Errors
    /// [`TransportError`] if closing failed.
    fn shutdown(&mut self) -> Result<(), TransportError>;
}

/// [`Transport`] over a [`ByteStream`]: no write size limit; a read returns only when the
/// buffer can be filled completely (FR-BT-01).
#[derive(Debug)]
pub struct StreamTransport<S, C = SystemClock> {
    stream: S,
    clock: C,
    pending: Vec<u8>,
}

impl<S: ByteStream> StreamTransport<S> {
    /// Wraps a connected stream.
    pub fn new(stream: S) -> Self {
        Self::with_clock(stream, SystemClock::new())
    }
}

impl<S: ByteStream, C: Clock> StreamTransport<S, C> {
    /// Wraps a connected stream; `clock` measures the timeouts of reading.
    pub fn with_clock(stream: S, clock: C) -> Self {
        Self {
            stream,
            clock,
            pending: Vec::new(),
        }
    }
}

/// An error of the system on a stream.
#[cfg_attr(not(feature = "bluetooth"), allow(dead_code))]
pub(crate) fn io_error(error: &io::Error) -> TransportError {
    match error.kind() {
        io::ErrorKind::PermissionDenied => TransportError::PermissionDenied(error.to_string()),
        io::ErrorKind::ConnectionRefused => TransportError::Refused(error.to_string()),
        io::ErrorKind::BrokenPipe
        | io::ErrorKind::ConnectionReset
        | io::ErrorKind::ConnectionAborted => TransportError::Disconnected,
        _ => TransportError::Io(error.to_string()),
    }
}

impl<S: ByteStream, C: Clock> Transport for StreamTransport<S, C> {
    fn write(&mut self, data: &[u8]) -> Result<(), TransportError> {
        self.stream.write_all(data)
    }

    /// Fills `buf` completely; bytes that arrived before a timeout are kept for the next read.
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, TransportError> {
        let deadline = self.clock.now() + timeout;
        while self.pending.len() < buf.len() {
            let remaining = deadline.saturating_sub(self.clock.now());
            if remaining.is_zero() {
                return Err(TransportError::Timeout);
            }
            let mut chunk = [0u8; CHUNK];
            match self.stream.read_some(&mut chunk, remaining)? {
                0 => return Err(TransportError::Disconnected),
                count => self.pending.extend_from_slice(&chunk[..count]),
            }
        }
        let len = buf.len();
        buf.copy_from_slice(&self.pending[..len]);
        self.pending.drain(..len);
        Ok(len)
    }

    fn close(&mut self) -> Result<(), TransportError> {
        self.stream.shutdown()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;
    use crate::MockClock;

    /// Plays back chunks; an empty queue is a timeout.
    #[derive(Default)]
    struct Chunks {
        reads: VecDeque<Result<Vec<u8>, TransportError>>,
        written: Vec<u8>,
        closed: bool,
        /// Every read takes `.1` on this clock.
        slow: Option<(MockClock, Duration)>,
    }

    impl ByteStream for Chunks {
        fn write_all(&mut self, data: &[u8]) -> Result<(), TransportError> {
            self.written.extend_from_slice(data);
            Ok(())
        }

        fn read_some(&mut self, buf: &mut [u8], _: Duration) -> Result<usize, TransportError> {
            if let Some((clock, duration)) = &self.slow {
                clock.advance(*duration);
            }
            let chunk = self
                .reads
                .pop_front()
                .unwrap_or(Err(TransportError::Timeout))?;
            buf[..chunk.len()].copy_from_slice(&chunk);
            Ok(chunk.len())
        }

        fn shutdown(&mut self) -> Result<(), TransportError> {
            self.closed = true;
            Ok(())
        }
    }

    fn transport(reads: Vec<Result<Vec<u8>, TransportError>>) -> StreamTransport<Chunks> {
        StreamTransport::new(Chunks {
            reads: reads.into(),
            ..Chunks::default()
        })
    }

    const TIMEOUT: Duration = Duration::from_millis(100);

    #[test]
    fn fr_bt_01_collects_until_32_bytes() {
        let status: Vec<u8> = (0..32).collect();
        let mut t = transport(vec![
            Ok(status[..5].to_vec()),
            Ok(status[5..20].to_vec()),
            Ok(status[20..].to_vec()),
        ]);
        let mut buf = [0u8; 32];
        assert_eq!(t.read(&mut buf, TIMEOUT), Ok(32));
        assert_eq!(buf.to_vec(), status);
    }

    #[test]
    fn fr_bt_01_partial_data_survives_a_timeout() {
        let status: Vec<u8> = (0..32).collect();
        let mut t = transport(vec![
            Ok(status[..10].to_vec()),
            Err(TransportError::Timeout),
            Ok(status[10..].to_vec()),
        ]);
        let mut buf = [0u8; 32];
        assert_eq!(t.read(&mut buf, TIMEOUT), Err(TransportError::Timeout));
        assert_eq!(t.read(&mut buf, TIMEOUT), Ok(32));
        assert_eq!(buf.to_vec(), status);
    }

    #[test]
    fn fr_bt_01_timeout_counts_for_the_whole_reply() {
        let clock = MockClock::new();
        let stream = Chunks {
            reads: (0..32).map(|byte| Ok(vec![byte])).collect(),
            slow: Some((clock.clone(), TIMEOUT / 10)),
            ..Chunks::default()
        };
        let mut t = StreamTransport::with_clock(stream, clock.clone());
        let mut buf = [0u8; 32];
        for _ in 0..3 {
            assert_eq!(t.read(&mut buf, TIMEOUT), Err(TransportError::Timeout));
        }
        assert_eq!(clock.now(), TIMEOUT * 3);
        assert_eq!(t.read(&mut buf, TIMEOUT), Ok(32));
        assert_eq!((buf[0], buf[31]), (0, 31));
    }

    #[test]
    fn fr_bt_01_two_replies_in_one_chunk() {
        let mut both = vec![1u8; 32];
        both.extend([2u8; 32]);
        let mut t = transport(vec![Ok(both)]);
        let mut buf = [0u8; 32];
        assert_eq!(t.read(&mut buf, TIMEOUT), Ok(32));
        assert_eq!(buf, [1u8; 32]);
        assert_eq!(t.read(&mut buf, TIMEOUT), Ok(32));
        assert_eq!(buf, [2u8; 32]);
    }

    #[test]
    fn fr_bt_01_end_of_stream_and_errors() {
        let mut buf = [0u8; 32];
        let mut ended = transport(vec![Ok(Vec::new())]);
        assert_eq!(
            ended.read(&mut buf, TIMEOUT),
            Err(TransportError::Disconnected)
        );
        let mut failing = transport(vec![Err(TransportError::Io("reset".into()))]);
        assert_eq!(
            failing.read(&mut buf, TIMEOUT),
            Err(TransportError::Io("reset".into()))
        );
    }

    #[test]
    fn fr_bt_01_write_and_close_pass_through() {
        let mut t = transport(Vec::new());
        // no 128-byte limit: one write of any size
        t.write(&[0u8; 1000]).unwrap();
        t.close().unwrap();
        assert_eq!(t.stream.written.len(), 1000);
        assert!(t.stream.closed);
    }
}
