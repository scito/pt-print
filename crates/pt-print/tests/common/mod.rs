// SPDX-License-Identifier: GPL-3.0-only
//! `CliRunner`: runs the CLI in-process and captures exit code and output (NFR-14).
//!
//! Uses the fonts of `tests/fonts` instead of the system fonts, so renderings are reproducible.
//! Grows with the milestones: transport mocks, `lp`, preview input, config directory.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
// Shared by several test binaries; each uses a part of it.
#![allow(dead_code)]

use std::cell::{OnceCell, RefCell};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use pt_print::preview::ImageViewer;
use pt_print_core::{Platform, SpoolError, Spooler, SystemFonts};
use pt_print_protocol::DeviceInfo;
use pt_print_protocol::device::find_by_name;
use pt_print_transport::MockClock;
use pt_print_transport::mock::{MockConnector, MockDiscovery, MockTransport};
use pt_print_transport::{NoBluetooth, TransportError};

/// Directory of the test fonts (Roboto, OFL-1.1).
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

/// Which streams cannot be written.
#[derive(Debug, Clone, Copy, Default)]
struct Full {
    stdout: bool,
    stderr: bool,
}

/// Runs `pt_print::run` like the binary, without starting a process.
#[derive(Debug, Default)]
pub struct CliRunner {
    full: Full,
    multi_label: bool,
    stdin: Vec<u8>,
    discovery: MockDiscovery,
    bluetooth: Option<MockConnector>,
    clock: MockClock,
    config_path: Option<PathBuf>,
    platform: Option<Platform>,
    terminal: bool,
    vars: Vec<(String, OsString)>,
    viewer: MockViewer,
    temp_dir: OnceCell<tempfile::TempDir>,
    spooler: MockSpooler,
}

/// Records the PNG files opened by `--preview`; can fail.
#[derive(Debug, Clone, Default)]
pub struct MockViewer {
    opened: Rc<RefCell<Vec<Vec<u8>>>>,
    error: Option<String>,
}

impl MockViewer {
    /// The PNGs shown, in order.
    pub fn opened(&self) -> Vec<Vec<u8>> {
        self.opened.borrow().clone()
    }
}

impl ImageViewer for MockViewer {
    fn open(&mut self, path: &Path) -> Result<(), String> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        self.opened
            .borrow_mut()
            .push(std::fs::read(path).expect("preview file exists while the viewer opens it"));
        Ok(())
    }
}

/// One call of `lp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpoolJob {
    pub png: Vec<u8>,
    pub args: Vec<String>,
}

/// Records `lp` calls and answers with a fixed result.
#[derive(Debug, Clone)]
pub struct MockSpooler {
    jobs: Rc<RefCell<Vec<SpoolJob>>>,
    result: Result<Vec<u8>, SpoolError>,
    /// The number of jobs that `lp` takes before `result`.
    accepted: usize,
}

impl Default for MockSpooler {
    fn default() -> Self {
        Self {
            jobs: Rc::default(),
            result: Ok(b"request id is PT-12 (1 file(s))\n".to_vec()),
            accepted: 0,
        }
    }
}

impl MockSpooler {
    /// The calls, in order.
    pub fn jobs(&self) -> Vec<SpoolJob> {
        self.jobs.borrow().clone()
    }
}

impl Spooler for MockSpooler {
    fn print(&mut self, png: &[u8], args: &[String]) -> Result<Vec<u8>, SpoolError> {
        self.jobs.borrow_mut().push(SpoolJob {
            png: png.to_vec(),
            args: args.to_vec(),
        });
        let number = self.jobs.borrow().len();
        if number <= self.accepted {
            return Ok(format!("request id is PT-{number} (1 file(s))\n").into_bytes());
        }
        self.result.clone()
    }
}

impl CliRunner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every invocation gets `--multi-label` (FR-CLI-03, Q-194).
    #[must_use]
    pub fn multi_label(mut self) -> Self {
        self.multi_label = true;
        self
    }

    /// Content of stdin (image path `-`).
    #[must_use]
    pub fn stdin(mut self, bytes: impl Into<Vec<u8>>) -> Self {
        self.stdin = bytes.into();
        self
    }

    /// A USB printer `model` on bus 1, device 7, answering through `mock` (FR-USB-01).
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

    /// A paired Bluetooth printer answering through `mock` (FR-BT-01); returns the connector to
    /// inspect the connection attempts.
    #[must_use]
    pub fn bluetooth(mut self, mock: &MockTransport) -> Self {
        self.bluetooth = Some(MockConnector::new(
            mock.clone().with_clock(self.clock.clone()),
        ));
        self
    }

    /// RFCOMM channels behave differently (FR-BT-03): `default` for every channel not in
    /// `channels`; a transport answers, an error fails the connection.
    #[must_use]
    pub fn bluetooth_channels(
        mut self,
        default: Result<&MockTransport, TransportError>,
        channels: &[(u8, Result<&MockTransport, TransportError>)],
    ) -> Self {
        let clocked = |result: &Result<&MockTransport, TransportError>| match result {
            Ok(mock) => Ok((*mock).clone().with_clock(self.clock.clone())),
            Err(error) => Err(error.clone()),
        };
        let mut connector = match default {
            Ok(mock) => MockConnector::new(mock.clone().with_clock(self.clock.clone())),
            Err(error) => MockConnector::failing(error),
        };
        for (channel, result) in channels {
            connector = connector.with_channel(*channel, clocked(result));
        }
        self.bluetooth = Some(connector);
        self
    }

    /// Bluetooth connections fail with `error`.
    #[must_use]
    pub fn bluetooth_failing(mut self, error: TransportError) -> Self {
        self.bluetooth = Some(MockConnector::failing(error));
        self
    }

    /// The serial ports the system reports (FR-PLT-02, Q-90); without a Bluetooth printer set up
    /// before, connections fail with "device not found".
    #[must_use]
    pub fn serial_ports(
        mut self,
        ports: Result<Vec<pt_print_transport::SerialPortInfo>, TransportError>,
    ) -> Self {
        let connector = self
            .bluetooth
            .take()
            .unwrap_or_else(|| MockConnector::failing(TransportError::NotFound));
        self.bluetooth = Some(connector.with_ports(ports));
        self
    }

    /// The paired Bluetooth devices the system reports (FR-EXT-14).
    #[must_use]
    pub fn paired(
        mut self,
        devices: Result<Vec<pt_print_transport::PairedDevice>, TransportError>,
    ) -> Self {
        let connector = self
            .bluetooth
            .take()
            .unwrap_or_else(|| MockConnector::failing(TransportError::NotFound));
        self.bluetooth = Some(connector.with_paired(devices));
        self
    }

    /// The state of a paired device from BlueZ (FR-EXT-19).
    #[must_use]
    pub fn paired_state(mut self, address: &str, state: pt_print_transport::PairedState) -> Self {
        let connector = self
            .bluetooth
            .take()
            .unwrap_or_else(|| MockConnector::failing(TransportError::NotFound));
        self.bluetooth = Some(connector.with_state(address, state));
        self
    }

    /// The `(address, channel)` of every Bluetooth connection attempt.
    pub fn bluetooth_attempts(&self) -> Vec<(String, u8)> {
        self.bluetooth
            .as_ref()
            .map_or_else(Vec::new, MockConnector::attempts)
    }

    /// The default configuration file (FR-CFG-01); none by default.
    #[must_use]
    pub fn config_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.config_path = Some(path.into());
        self
    }

    /// The option set and rules of `platform`; Linux by default, whatever the tests run on.
    #[must_use]
    pub fn platform(mut self, platform: Platform) -> Self {
        self.platform = Some(platform);
        self
    }

    /// stdin is an interactive terminal with a graphical environment (`DISPLAY=:0`), as
    /// `--preview` requires (FR-PRV-01).
    #[must_use]
    pub fn interactive(self) -> Self {
        self.terminal(true).var("DISPLAY", ":0")
    }

    /// Whether stdin is a terminal.
    #[must_use]
    pub fn terminal(mut self, terminal: bool) -> Self {
        self.terminal = terminal;
        self
    }

    /// An environment variable.
    #[must_use]
    pub fn var(mut self, name: &str, value: &str) -> Self {
        self.vars.push((name.into(), value.into()));
        self
    }

    /// The image viewer fails with `reason`.
    #[must_use]
    pub fn viewer_failing(mut self, reason: &str) -> Self {
        self.viewer.error = Some(reason.into());
        self
    }

    /// The viewer, to inspect the images shown.
    pub fn viewer(&self) -> MockViewer {
        self.viewer.clone()
    }

    /// The directory for temporary files; it exists as long as the runner.
    pub fn temp_dir(&self) -> &Path {
        self.temp_dir
            .get_or_init(|| tempfile::tempdir().expect("temporary directory"))
            .path()
    }

    /// `lp` answers with `result` (stdout or error).
    #[must_use]
    pub fn lp_result(mut self, result: Result<&[u8], SpoolError>) -> Self {
        self.spooler.result = result.map(<[u8]>::to_vec);
        self
    }

    /// `lp` takes this many jobs before it answers with [`lp_result`](Self::lp_result).
    #[must_use]
    pub fn lp_accepts(mut self, jobs: usize) -> Self {
        self.spooler.accepted = jobs;
        self
    }

    /// The `lp` mock, to inspect the calls.
    pub fn spooler(&self) -> MockSpooler {
        self.spooler.clone()
    }

    /// The device list of the discovery (e.g. empty, failing).
    #[must_use]
    pub fn discovery(mut self, discovery: MockDiscovery) -> Self {
        self.discovery = discovery;
        self
    }

    /// stdout that cannot be written, as `> /dev/full`.
    pub fn stdout_full(mut self) -> Self {
        self.full.stdout = true;
        self
    }

    /// stderr that cannot be written, as `2> /dev/full`.
    pub fn stderr_full(mut self) -> Self {
        self.full.stderr = true;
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
            .chain(self.multi_label.then(|| "--multi-label".into()))
            .chain(args.into_iter().map(Into::into))
            .collect();
        let mut stdin = self.stdin.as_slice();
        let mut fonts = SystemFonts::from_paths([fonts_dir()]);
        let mut discovery = self.discovery.clone();
        let mut bluetooth: Box<dyn pt_print_transport::BluetoothConnector> = match &self.bluetooth {
            Some(connector) => Box::new(connector.clone()),
            None => Box::new(NoBluetooth),
        };
        let mut viewer = self.viewer.clone();
        let mut spooler = self.spooler.clone();
        let vars = |name: &str| {
            self.vars
                .iter()
                .rev()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        };
        let code = {
            // no space in an empty slice
            let mut full: &mut [u8] = &mut [];
            let stdout: &mut dyn std::io::Write = if self.full.stdout {
                &mut full
            } else {
                &mut stdout
            };
            let mut full_stderr: &mut [u8] = &mut [];
            let stderr: &mut dyn std::io::Write = if self.full.stderr {
                &mut full_stderr
            } else {
                &mut stderr
            };
            let mut env = pt_print::Env {
                stdout,
                stderr,
                stdin: &mut stdin,
                fonts: &mut fonts,
                discovery: &mut discovery,
                bluetooth: bluetooth.as_mut(),
                clock: &self.clock,
                platform: self.platform.unwrap_or(Platform::Linux),
                config_path: self.config_path.clone(),
                stdin_is_terminal: self.terminal,
                vars: &vars,
                viewer: &mut viewer,
                temp_dir: self.temp_dir().to_path_buf(),
                spooler: &mut spooler,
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
