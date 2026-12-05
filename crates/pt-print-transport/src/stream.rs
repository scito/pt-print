// SPDX-License-Identifier: GPL-3.0-only
//! Transports over a byte stream without packet boundaries (Bluetooth RFCOMM, FR-BT-01).
//!
//! The printer's 32-byte status replies may arrive in pieces. [`StreamTransport`] collects bytes
//! until a read buffer is full, so the protocol layer sees whole replies as over USB.

use std::time::{Duration, Instant};

use crate::{Transport, TransportError};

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
pub struct StreamTransport<S> {
    stream: S,
    pending: Vec<u8>,
}

impl<S: ByteStream> StreamTransport<S> {
    /// Wraps a connected stream.
    pub fn new(stream: S) -> Self {
        Self {
            stream,
            pending: Vec::new(),
        }
    }
}

impl<S: ByteStream> Transport for StreamTransport<S> {
    fn write(&mut self, data: &[u8]) -> Result<(), TransportError> {
        self.stream.write_all(data)
    }

    /// Fills `buf` completely; bytes that arrived before a timeout are kept for the next read.
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, TransportError> {
        let start = Instant::now();
        while self.pending.len() < buf.len() {
            let remaining = timeout.saturating_sub(start.elapsed());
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

    /// Plays back chunks; an empty queue is a timeout.
    #[derive(Default)]
    struct Chunks {
        reads: VecDeque<Result<Vec<u8>, TransportError>>,
        written: Vec<u8>,
        closed: bool,
    }

    impl ByteStream for Chunks {
        fn write_all(&mut self, data: &[u8]) -> Result<(), TransportError> {
            self.written.extend_from_slice(data);
            Ok(())
        }

        fn read_some(&mut self, buf: &mut [u8], _: Duration) -> Result<usize, TransportError> {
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
