// SPDX-License-Identifier: GPL-3.0-only
//! Bluetooth RFCOMM with `bluer` (FR-BT-01, ADR 0006; Linux only).
//!
//! `bluer` is asynchronous; each connection runs its own single-threaded `tokio` runtime and
//! blocks on it, so the rest of `pt-print` stays synchronous. The printer must already be paired
//! (BlueZ). Only the RFCOMM socket part of `bluer` is used: no D-Bus.
//!
//! Not covered by automatic tests (needs hardware); see `docs/device-tests.md`. The stream
//! handling is tested in [`crate::stream`].

use std::io;
use std::time::Duration;

use bluer::Address;
use bluer::rfcomm::{SocketAddr, Stream};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::runtime::{Builder, Runtime};

use crate::stream::{ByteStream, StreamTransport};
use crate::{BluetoothConnector, PairedDevice, PairedState, Transport, TransportError};

/// Connects to paired printers over RFCOMM (FR-BT-01).
#[derive(Debug, Default)]
pub struct RfcommConnector;

impl RfcommConnector {
    /// Creates the connector.
    pub fn new() -> Self {
        Self
    }
}

impl BluetoothConnector for RfcommConnector {
    fn connect(
        &mut self,
        address: &str,
        channel: u8,
    ) -> Result<Box<dyn Transport>, TransportError> {
        let address: Address = address
            .parse()
            .map_err(|error: bluer::InvalidAddress| TransportError::Io(error.to_string()))?;
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| io_error(&error))?;
        let stream = runtime
            .block_on(Stream::connect(SocketAddr::new(address, channel)))
            .map_err(|error| io_error(&error))?;
        Ok(Box::new(StreamTransport::new(Rfcomm { runtime, stream })))
    }

    fn paired(&mut self, limit: Duration) -> Result<Vec<PairedDevice>, TransportError> {
        crate::bluetoothctl::paired_devices(limit)
    }

    fn paired_state(
        &mut self,
        address: &str,
        limit: Duration,
    ) -> Result<PairedState, TransportError> {
        crate::bluetoothctl::device_state(address, limit)
    }
}

struct Rfcomm {
    runtime: Runtime,
    stream: Stream,
}

impl ByteStream for Rfcomm {
    fn write_all(&mut self, data: &[u8]) -> Result<(), TransportError> {
        let Self { runtime, stream } = self;
        runtime
            .block_on(async {
                stream.write_all(data).await?;
                stream.flush().await
            })
            .map_err(|error| io_error(&error))
    }

    fn read_some(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, TransportError> {
        let Self { runtime, stream } = self;
        match runtime.block_on(async { tokio::time::timeout(timeout, stream.read(buf)).await }) {
            Ok(Ok(count)) => Ok(count),
            Ok(Err(error)) => Err(io_error(&error)),
            Err(_) => Err(TransportError::Timeout),
        }
    }

    fn shutdown(&mut self) -> Result<(), TransportError> {
        let Self { runtime, stream } = self;
        runtime
            .block_on(stream.shutdown())
            .map_err(|error| io_error(&error))
    }
}

fn io_error(error: &io::Error) -> TransportError {
    match error.kind() {
        io::ErrorKind::PermissionDenied => TransportError::PermissionDenied(error.to_string()),
        io::ErrorKind::ConnectionRefused => TransportError::Refused(error.to_string()),
        io::ErrorKind::BrokenPipe
        | io::ErrorKind::ConnectionReset
        | io::ErrorKind::ConnectionAborted => TransportError::Disconnected,
        _ => TransportError::Io(error.to_string()),
    }
}
