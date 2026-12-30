// SPDX-License-Identifier: GPL-3.0-only
//! Scriptable test doubles for [`Transport`], [`DeviceDiscovery`] and [`BluetoothConnector`]
//! (NFR-14).
//!
//! The mock knows nothing about Brother commands: it records bytes and plays back prepared
//! responses. Clones share their state, so a test keeps one clone for inspection and hands
//! another (boxed) to the code under test.
//!
//! ```
//! use std::time::Duration;
//! use pt_print_transport::Transport;
//! use pt_print_transport::mock::MockTransport;
//!
//! let mock = MockTransport::new();
//! mock.respond_after(b"\x1b\x69\x53", vec![0x80; 32]);
//!
//! let mut transport: Box<dyn Transport> = Box::new(mock.clone());
//! transport.write(b"\x1b\x69\x53").unwrap();
//! let mut buf = [0u8; 32];
//! assert_eq!(transport.read(&mut buf, Duration::from_millis(100)).unwrap(), 32);
//! transport.close().unwrap();
//!
//! assert_eq!(mock.written(), b"\x1b\x69\x53");
//! mock.finish().unwrap();
//! ```

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::rc::Rc;
use std::time::Duration;

use crate::{
    BluetoothConnector, DeviceDiscovery, MockClock, PairedDevice, PairedState, SerialPortInfo,
    Transport, TransportError, UsbDeviceInfo,
};

/// One prepared reaction to a `read` call.
#[derive(Debug, Clone)]
enum Step {
    /// Data that becomes readable once `trigger` was written (if any).
    Data {
        trigger: Option<Vec<u8>>,
        data: Vec<u8>,
    },
    /// An error returned by `read`.
    Error(TransportError),
}

/// One entry of the transcript: bytes written or read, in the order they happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exchange {
    /// The bytes of one `write` call.
    Write(Vec<u8>),
    /// The bytes returned by one successful `read` call.
    Read(Vec<u8>),
}

#[derive(Debug, Default)]
struct State {
    transcript: Vec<Exchange>,
    written: Vec<u8>,
    writes: Vec<Vec<u8>>,
    steps: VecDeque<Step>,
    /// Position in `written` from which the trigger of the next step is searched.
    trigger_from: usize,
    write_fault: Option<WriteFault>,
    close_error: Option<TransportError>,
    closed: bool,
    clock: Option<MockClock>,
}

#[derive(Debug, Clone)]
enum WriteFault {
    /// The next `write` fails without writing anything.
    Fail(TransportError),
    /// Every `write` fails without writing anything.
    FailAll(TransportError),
    /// Writing stops after this many further bytes; the write that crosses it fails.
    ShortAfter(usize),
}

/// A [`Transport`] that records all writes and returns scripted responses (NFR-14).
///
/// Reading without a ready response is a [`TransportError::Timeout`] (strict mode); with a
/// [`MockClock`] attached, the timeout advances the clock instead of waiting.
#[derive(Debug, Clone, Default)]
pub struct MockTransport {
    state: Rc<RefCell<State>>,
}

impl MockTransport {
    /// Creates a mock without responses.
    pub fn new() -> Self {
        Self::default()
    }

    /// Attaches a clock that is advanced by the timeout of every `read` that times out.
    #[must_use]
    pub fn with_clock(self, clock: MockClock) -> Self {
        self.state.borrow_mut().clock = Some(clock);
        self
    }

    /// Queues a response that is readable immediately.
    pub fn respond(&self, data: impl Into<Vec<u8>>) {
        self.push(Step::Data {
            trigger: None,
            data: data.into(),
        });
    }

    /// Queues a response that becomes readable only after `trigger` was written.
    ///
    /// The trigger is searched in the bytes written since the previous response was taken, so a
    /// test detects a response that would be read before its request.
    pub fn respond_after(&self, trigger: &[u8], data: impl Into<Vec<u8>>) {
        self.push(Step::Data {
            trigger: Some(trigger.to_vec()),
            data: data.into(),
        });
    }

    /// Queues a response that is delivered in pieces, one piece per `read` (e.g. 5 + 27 bytes as
    /// over RFCOMM). The first piece waits for `trigger`, if given.
    pub fn respond_chunked(&self, trigger: Option<&[u8]>, chunks: &[&[u8]]) {
        for (index, chunk) in chunks.iter().enumerate() {
            let trigger = if index == 0 {
                trigger.map(<[u8]>::to_vec)
            } else {
                None
            };
            self.push(Step::Data {
                trigger,
                data: chunk.to_vec(),
            });
        }
    }

    /// Queues an error for the next `read` that reaches it.
    pub fn fail_read(&self, error: TransportError) {
        self.push(Step::Error(error));
    }

    /// Lets the next `write` fail with `error`; nothing of it is recorded.
    pub fn fail_next_write(&self, error: TransportError) {
        self.state.borrow_mut().write_fault = Some(WriteFault::Fail(error));
    }

    /// Lets every further `write` fail with `error`, like a port that accepts no data (Q-164).
    pub fn fail_writes(&self, error: TransportError) {
        self.state.borrow_mut().write_fault = Some(WriteFault::FailAll(error));
    }

    /// Accepts `bytes` more bytes; the write that exceeds them records only the accepted part
    /// and fails with [`TransportError::Io`] (incomplete write).
    pub fn short_write_after(&self, bytes: usize) {
        self.state.borrow_mut().write_fault = Some(WriteFault::ShortAfter(bytes));
    }

    /// Lets `close` fail with `error`.
    pub fn fail_close(&self, error: TransportError) {
        self.state.borrow_mut().close_error = Some(error);
    }

    /// All bytes written so far, in order.
    pub fn written(&self) -> Vec<u8> {
        self.state.borrow().written.clone()
    }

    /// The bytes of each `write` call, to check packet boundaries (FR-USB-01, E21).
    pub fn writes(&self) -> Vec<Vec<u8>> {
        self.state.borrow().writes.clone()
    }

    /// Returns all bytes written so far and clears the record.
    pub fn take_written(&self) -> Vec<u8> {
        let mut state = self.state.borrow_mut();
        state.writes.clear();
        state.trigger_from = 0;
        std::mem::take(&mut state.written)
    }

    /// All writes and successful reads in order (for annotated snapshots, NFR-14).
    pub fn transcript(&self) -> Vec<Exchange> {
        self.state.borrow().transcript.clone()
    }

    /// Whether `close` was called successfully.
    pub fn is_closed(&self) -> bool {
        self.state.borrow().closed
    }

    /// Checks that all prepared responses were taken and the transport was closed.
    ///
    /// # Errors
    /// A description of every unmet expectation.
    pub fn finish(&self) -> Result<(), String> {
        let state = self.state.borrow();
        let mut problems = String::new();
        if !state.steps.is_empty() {
            let _ = write!(
                problems,
                "{} prepared response(s) not read; ",
                state.steps.len()
            );
        }
        if !state.closed {
            problems.push_str("transport not closed; ");
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.trim_end_matches("; ").to_owned())
        }
    }

    fn push(&self, step: Step) {
        self.state.borrow_mut().steps.push_back(step);
    }
}

impl State {
    fn front_ready(&self) -> bool {
        match self.steps.front() {
            Some(Step::Data {
                trigger: Some(trigger),
                ..
            }) => contains(&self.written[self.trigger_from..], trigger),
            Some(_) => true,
            None => false,
        }
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty()
        || haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

impl Transport for MockTransport {
    fn write(&mut self, data: &[u8]) -> Result<(), TransportError> {
        let mut state = self.state.borrow_mut();
        if state.closed {
            return Err(TransportError::Disconnected);
        }
        match state.write_fault.take() {
            Some(WriteFault::Fail(error)) => return Err(error),
            Some(WriteFault::FailAll(error)) => {
                state.write_fault = Some(WriteFault::FailAll(error.clone()));
                return Err(error);
            }
            Some(WriteFault::ShortAfter(remaining)) if data.len() > remaining => {
                let accepted = data[..remaining].to_vec();
                state.written.extend_from_slice(&accepted);
                state.transcript.push(Exchange::Write(accepted.clone()));
                state.writes.push(accepted);
                return Err(TransportError::Io(format!(
                    "incomplete write: {remaining} of {} bytes",
                    data.len()
                )));
            }
            Some(WriteFault::ShortAfter(remaining)) => {
                state.write_fault = Some(WriteFault::ShortAfter(remaining - data.len()));
            }
            None => {}
        }
        state.written.extend_from_slice(data);
        state.writes.push(data.to_vec());
        state.transcript.push(Exchange::Write(data.to_vec()));
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, TransportError> {
        let mut state = self.state.borrow_mut();
        if state.closed {
            return Err(TransportError::Disconnected);
        }
        if !state.front_ready() {
            if let Some(clock) = &state.clock {
                clock.advance(timeout);
            }
            return Err(TransportError::Timeout);
        }
        let written_len = state.written.len();
        match state.steps.pop_front() {
            Some(Step::Error(error)) => {
                state.trigger_from = written_len;
                Err(error)
            }
            Some(Step::Data { data, .. }) => {
                let count = data.len().min(buf.len());
                buf[..count].copy_from_slice(&data[..count]);
                state
                    .transcript
                    .push(Exchange::Read(data[..count].to_vec()));
                if count < data.len() {
                    // The rest stays readable without a trigger.
                    state.steps.push_front(Step::Data {
                        trigger: None,
                        data: data[count..].to_vec(),
                    });
                } else {
                    state.trigger_from = written_len;
                }
                Ok(count)
            }
            None => Err(TransportError::Timeout),
        }
    }

    fn close(&mut self) -> Result<(), TransportError> {
        let mut state = self.state.borrow_mut();
        if let Some(error) = state.close_error.take() {
            return Err(error);
        }
        state.closed = true;
        Ok(())
    }
}

/// A [`DeviceDiscovery`] with a prepared device list (NFR-14).
///
/// Typical lists: no device, a P-Lite device, an unsupported device, several printers.
#[derive(Debug, Clone, Default)]
pub struct MockDiscovery {
    devices: Vec<(UsbDeviceInfo, Result<MockTransport, TransportError>)>,
    list_error: Option<TransportError>,
}

impl MockDiscovery {
    /// Creates a discovery that finds no device.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a device that opens as `transport`.
    #[must_use]
    pub fn with_device(mut self, info: UsbDeviceInfo, transport: MockTransport) -> Self {
        self.devices.push((info, Ok(transport)));
        self
    }

    /// Adds a device whose `open` fails with `error`.
    #[must_use]
    pub fn with_failing_device(mut self, info: UsbDeviceInfo, error: TransportError) -> Self {
        self.devices.push((info, Err(error)));
        self
    }

    /// Lets the enumeration itself fail.
    #[must_use]
    pub fn failing(mut self, error: TransportError) -> Self {
        self.list_error = Some(error);
        self
    }

    /// Shorthand for a Brother device (vendor `0x04f9`) on bus 1.
    pub fn brother(product_id: u16, address: u8) -> UsbDeviceInfo {
        UsbDeviceInfo {
            vendor_id: 0x04f9,
            product_id,
            bus: 1,
            address,
            serial: None,
            access: None,
        }
    }
}

/// A [`BluetoothConnector`] that hands out one prepared transport or fails (NFR-14); single
/// RFCOMM channels can behave differently ([`MockConnector::with_channel`], FR-BT-03).
///
/// Clones share the list of connection attempts.
#[derive(Debug, Clone)]
pub struct MockConnector {
    result: Result<MockTransport, TransportError>,
    channels: Vec<(u8, Result<MockTransport, TransportError>)>,
    attempts: Rc<RefCell<Vec<(String, u8)>>>,
    ports: Result<Vec<SerialPortInfo>, TransportError>,
    paired: Result<Vec<PairedDevice>, TransportError>,
    states: Vec<(String, PairedState)>,
}

impl MockConnector {
    /// Connections succeed with `transport`.
    pub fn new(transport: MockTransport) -> Self {
        Self {
            result: Ok(transport),
            channels: Vec::new(),
            attempts: Rc::default(),
            ports: Ok(Vec::new()),
            paired: Ok(Vec::new()),
            states: Vec::new(),
        }
    }

    /// Connections fail with `error`.
    pub fn failing(error: TransportError) -> Self {
        Self {
            result: Err(error),
            channels: Vec::new(),
            attempts: Rc::default(),
            ports: Ok(Vec::new()),
            paired: Ok(Vec::new()),
            states: Vec::new(),
        }
    }

    /// Connections to RFCOMM `channel` give `result` instead of the default.
    #[must_use]
    pub fn with_channel(
        mut self,
        channel: u8,
        result: Result<MockTransport, TransportError>,
    ) -> Self {
        self.channels.push((channel, result));
        self
    }

    /// The serial ports that [`BluetoothConnector::ports`] reports (default: none, Q-90).
    #[must_use]
    pub fn with_ports(mut self, ports: Result<Vec<SerialPortInfo>, TransportError>) -> Self {
        self.ports = ports;
        self
    }

    /// The devices that [`BluetoothConnector::paired`] reports (default: none, FR-EXT-14).
    #[must_use]
    pub fn with_paired(mut self, paired: Result<Vec<PairedDevice>, TransportError>) -> Self {
        self.paired = paired;
        self
    }

    /// The state that [`BluetoothConnector::paired_state`] reports for `address`; other
    /// addresses give an error (FR-EXT-19).
    #[must_use]
    pub fn with_state(mut self, address: &str, state: PairedState) -> Self {
        self.states.push((address.to_owned(), state));
        self
    }

    /// The `(address, channel)` of every connection attempt; a serial port appears as
    /// `(port, 0)`.
    pub fn attempts(&self) -> Vec<(String, u8)> {
        self.attempts.borrow().clone()
    }
}

impl BluetoothConnector for MockConnector {
    fn paired(&mut self, _limit: Duration) -> Result<Vec<PairedDevice>, TransportError> {
        self.paired.clone()
    }

    fn paired_state(
        &mut self,
        address: &str,
        _limit: Duration,
    ) -> Result<PairedState, TransportError> {
        self.states
            .iter()
            .find(|(known, _)| known == address)
            .map(|(_, state)| *state)
            .ok_or_else(|| TransportError::Io(format!("Device {address} not available")))
    }

    fn connect(
        &mut self,
        address: &str,
        channel: u8,
    ) -> Result<Box<dyn Transport>, TransportError> {
        self.attempts
            .borrow_mut()
            .push((address.to_owned(), channel));
        match self.channels.iter().find(|(number, _)| *number == channel) {
            Some((_, Ok(mock))) => Ok(Box::new(mock.clone())),
            Some((_, Err(error))) => Err(error.clone()),
            None => self.transport(),
        }
    }

    fn open_port(&mut self, port: &str) -> Result<Box<dyn Transport>, TransportError> {
        self.attempts.borrow_mut().push((port.to_owned(), 0));
        self.transport()
    }

    fn ports(&mut self) -> Result<Vec<SerialPortInfo>, TransportError> {
        self.ports.clone()
    }
}

impl MockConnector {
    fn transport(&self) -> Result<Box<dyn Transport>, TransportError> {
        match &self.result {
            Ok(mock) => Ok(Box::new(mock.clone())),
            Err(error) => Err(error.clone()),
        }
    }
}

impl DeviceDiscovery for MockDiscovery {
    fn devices(&mut self) -> Result<Vec<UsbDeviceInfo>, TransportError> {
        if let Some(error) = &self.list_error {
            return Err(error.clone());
        }
        Ok(self.devices.iter().map(|(info, _)| info.clone()).collect())
    }

    fn open(&mut self, device: &UsbDeviceInfo) -> Result<Box<dyn Transport>, TransportError> {
        let (_, transport) = self
            .devices
            .iter()
            .find(|(info, _)| info == device)
            .ok_or(TransportError::NotFound)?;
        match transport {
            Ok(mock) => Ok(Box::new(mock.clone())),
            Err(error) => Err(error.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS_REQUEST: &[u8] = b"\x1b\x69\x53";
    const T: Duration = Duration::from_millis(100);

    #[test]
    fn records_writes_and_boundaries() {
        let mock = MockTransport::new();
        let mut transport = mock.clone();
        transport.write(b"ab").unwrap();
        transport.write(b"c").unwrap();
        assert_eq!(mock.written(), b"abc");
        assert_eq!(mock.writes(), vec![b"ab".to_vec(), b"c".to_vec()]);
        assert_eq!(mock.take_written(), b"abc");
        assert_eq!(mock.written(), Vec::<u8>::new());
    }

    #[test]
    fn response_waits_for_trigger() {
        let mock = MockTransport::new();
        mock.respond_after(STATUS_REQUEST, vec![1, 2, 3]);
        let mut transport = mock.clone();
        let mut buf = [0u8; 32];
        assert_eq!(transport.read(&mut buf, T), Err(TransportError::Timeout));
        transport.write(STATUS_REQUEST).unwrap();
        assert_eq!(transport.read(&mut buf, T), Ok(3));
        assert_eq!(&buf[..3], &[1, 2, 3]);
    }

    #[test]
    fn second_response_needs_a_new_trigger() {
        let mock = MockTransport::new();
        mock.respond_after(STATUS_REQUEST, vec![1]);
        mock.respond_after(STATUS_REQUEST, vec![2]);
        let mut transport = mock.clone();
        let mut buf = [0u8; 1];
        transport.write(STATUS_REQUEST).unwrap();
        assert_eq!(transport.read(&mut buf, T), Ok(1));
        assert_eq!(transport.read(&mut buf, T), Err(TransportError::Timeout));
        transport.write(STATUS_REQUEST).unwrap();
        assert_eq!(transport.read(&mut buf, T), Ok(1));
        assert_eq!(buf, [2]);
    }

    #[test]
    fn chunked_response_fa_bt_01() {
        let mock = MockTransport::new();
        mock.respond_chunked(None, &[&[0; 5], &[1; 27]]);
        let mut transport = mock.clone();
        let mut buf = [0u8; 32];
        assert_eq!(transport.read(&mut buf, T), Ok(5));
        assert_eq!(transport.read(&mut buf, T), Ok(27));
    }

    #[test]
    fn small_buffer_keeps_the_rest() {
        let mock = MockTransport::new();
        mock.respond(vec![1, 2, 3]);
        let mut transport = mock.clone();
        let mut buf = [0u8; 2];
        assert_eq!(transport.read(&mut buf, T), Ok(2));
        assert_eq!(transport.read(&mut buf, T), Ok(1));
        assert_eq!(buf[0], 3);
    }

    #[test]
    fn timeout_advances_mock_clock() {
        let clock = MockClock::new();
        let mut transport = MockTransport::new().with_clock(clock.clone());
        let mut buf = [0u8; 1];
        assert_eq!(
            transport.read(&mut buf, Duration::from_secs(30)),
            Err(TransportError::Timeout)
        );
        assert_eq!(crate::Clock::now(&clock), Duration::from_secs(30));
    }

    #[test]
    fn injected_faults() {
        let mock = MockTransport::new();
        mock.fail_read(TransportError::Disconnected);
        mock.fail_next_write(TransportError::Io("boom".into()));
        mock.fail_close(TransportError::Io("close".into()));
        let mut transport = mock.clone();
        let mut buf = [0u8; 1];
        assert_eq!(
            transport.read(&mut buf, T),
            Err(TransportError::Disconnected)
        );
        assert_eq!(
            transport.write(b"x"),
            Err(TransportError::Io("boom".into()))
        );
        assert_eq!(mock.written(), Vec::<u8>::new());
        assert_eq!(transport.close(), Err(TransportError::Io("close".into())));
        assert!(!mock.is_closed());
    }

    #[test]
    fn short_write() {
        let mock = MockTransport::new();
        mock.short_write_after(3);
        let mut transport = mock.clone();
        transport.write(b"ab").unwrap();
        assert!(matches!(transport.write(b"cd"), Err(TransportError::Io(_))));
        assert_eq!(mock.written(), b"abc");
    }

    #[test]
    fn finish_reports_unread_responses_and_missing_close() {
        let mock = MockTransport::new();
        mock.respond(vec![1]);
        let error = mock.finish().unwrap_err();
        assert!(error.contains("1 prepared response(s) not read"), "{error}");
        assert!(error.contains("not closed"), "{error}");
    }

    #[test]
    fn closed_transport_is_disconnected() {
        let mut transport = MockTransport::new();
        transport.close().unwrap();
        assert_eq!(transport.write(b"x"), Err(TransportError::Disconnected));
    }

    #[test]
    fn discovery_lists_and_opens() {
        let printer = MockTransport::new();
        let info = MockDiscovery::brother(0x20af, 7);
        let other = MockDiscovery::brother(0x2030, 8);
        let mut discovery = MockDiscovery::new()
            .with_device(info.clone(), printer.clone())
            .with_failing_device(
                other.clone(),
                TransportError::PermissionDenied("udev".into()),
            );
        assert_eq!(
            discovery.devices().unwrap(),
            vec![info.clone(), other.clone()]
        );
        let mut transport = discovery.open(&info).unwrap();
        transport.write(b"x").unwrap();
        assert_eq!(printer.written(), b"x");
        assert!(matches!(
            discovery.open(&other),
            Err(TransportError::PermissionDenied(_))
        ));
    }

    #[test]
    fn discovery_failure() {
        let mut discovery = MockDiscovery::new().failing(TransportError::Io("usb".into()));
        assert_eq!(discovery.devices(), Err(TransportError::Io("usb".into())));
    }
}
