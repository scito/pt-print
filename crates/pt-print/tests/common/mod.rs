//! `CliRunner`: runs the CLI in-process and captures exit code and output (NFA-14).
//!
//! Uses the fonts of `tests/fonts` instead of the system fonts, so renderings are reproducible.
//! Grows with the milestones: transport mocks, `lp`, preview input, config directory.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
// Shared by several test binaries; each uses a part of it.
#![allow(dead_code)]

use std::ffi::OsString;
use std::path::PathBuf;

use pt_print_core::SystemFonts;
use pt_print_protocol::DeviceInfo;
use pt_print_protocol::device::find_by_name;
use pt_print_transport::MockClock;
use pt_print_transport::mock::{MockConnector, MockDiscovery, MockTransport};
use pt_print_transport::{NoBluetooth, TransportError};

/// Directory of the test fonts (Roboto, Apache-2.0).
pub fn fonts_dir() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts"))
}

/// Result of one run.
#[derive(Debug)]
pub struct Outcome {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

/// Runs `pt_print::run` like the binary, without starting a process.
#[derive(Debug, Default)]
pub struct CliRunner {
    stdin: Vec<u8>,
    discovery: MockDiscovery,
    bluetooth: Option<MockConnector>,
    clock: MockClock,
}

impl CliRunner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Content of stdin (image path `-`).
    #[must_use]
    pub fn stdin(mut self, bytes: impl Into<Vec<u8>>) -> Self {
        self.stdin = bytes.into();
        self
    }

    /// A USB printer `model` on bus 1, device 7, answering through `mock` (FA-USB-01).
    #[must_use]
    pub fn usb(mut self, model: &str, mock: &MockTransport) -> Self {
        let device: &DeviceInfo = find_by_name(model)
            .or_else(|| pt_print_protocol::DEVICES.iter().find(|d| d.name == model))
            .expect("model in the device table");
        let info = MockDiscovery::brother(device.product_id, 7);
        self.discovery = self
            .discovery
            .with_device(info, mock.clone().with_clock(self.clock.clone()));
        self
    }

    /// A paired Bluetooth printer answering through `mock` (FA-BT-01); returns the connector to
    /// inspect the connection attempts.
    #[must_use]
    pub fn bluetooth(mut self, mock: &MockTransport) -> Self {
        self.bluetooth = Some(MockConnector::new(
            mock.clone().with_clock(self.clock.clone()),
        ));
        self
    }

    /// Bluetooth connections fail with `error`.
    #[must_use]
    pub fn bluetooth_failing(mut self, error: TransportError) -> Self {
        self.bluetooth = Some(MockConnector::failing(error));
        self
    }

    /// The `(address, channel)` of every Bluetooth connection attempt.
    pub fn bluetooth_attempts(&self) -> Vec<(String, u8)> {
        self.bluetooth
            .as_ref()
            .map_or_else(Vec::new, MockConnector::attempts)
    }

    /// The device list of the discovery (e.g. empty, failing).
    #[must_use]
    pub fn discovery(mut self, discovery: MockDiscovery) -> Self {
        self.discovery = discovery;
        self
    }

    /// The clock the printer side uses.
    pub fn clock(&self) -> MockClock {
        self.clock.clone()
    }

    /// Runs with `args` (without the program name).
    pub fn invoke<I, S>(&self, args: I) -> Outcome
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let command_line: Vec<OsString> = std::iter::once("pt-print".into())
            .chain(args.into_iter().map(Into::into))
            .collect();
        let mut stdin = self.stdin.as_slice();
        let mut fonts = SystemFonts::from_paths([fonts_dir()]);
        let mut discovery = self.discovery.clone();
        let mut bluetooth: Box<dyn pt_print_transport::BluetoothConnector> = match &self.bluetooth {
            Some(connector) => Box::new(connector.clone()),
            None => Box::new(NoBluetooth),
        };
        let code = {
            let mut env = pt_print::Env {
                stdout: &mut stdout,
                stderr: &mut stderr,
                stdin: &mut stdin,
                fonts: &mut fonts,
                discovery: &mut discovery,
                bluetooth: bluetooth.as_mut(),
                clock: &self.clock,
            };
            pt_print::run(command_line, &mut env)
        };
        Outcome {
            code,
            stdout: String::from_utf8(stdout).expect("stdout is UTF-8"),
            stderr: String::from_utf8(stderr).expect("stderr is UTF-8"),
        }
    }
}

impl Outcome {
    /// Asserts exit code 1 and exactly `pt-print: <message>: <strerror>` on stderr.
    #[track_caller]
    pub fn assert_validation(&self, message: &str, strerror: &str) {
        assert_eq!(
            self.stderr,
            format!("pt-print: {message}: {strerror}\n"),
            "{self:?}"
        );
        assert_eq!(self.code, 1, "{self:?}");
    }

    #[track_caller]
    pub fn assert_einval(&self, message: &str) {
        self.assert_validation(message, "Invalid argument");
    }
}
