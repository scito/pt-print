// SPDX-License-Identifier: GPL-3.0-only
//! Finding and opening the printer: USB, Bluetooth and serial ports (FR-USB-01, FR-BT, FR-PLT-02,
//! FR-EXT-02, FR-EXT-14, FR-EXT-16).

use std::cell::RefCell;
use std::time::Duration;

use pt_print_protocol::device::{
    DeviceFlags, find_by_name, find_by_usb_id, model_of_bluetooth_name,
};
use pt_print_protocol::session::Session;
use pt_print_protocol::{
    BluetoothConnector, Clock, DeviceDiscovery, DeviceInfo, PairedDevice, PairedState,
    SerialPortKind, Transport, TransportError, UsbDeviceInfo,
};

use super::Devices;
use super::error::PrinterError;
use super::events::{DebugSink, Event, Reporter, flush};
use crate::request::{AUTO_BT_CHANNELS, BtAddress, BtChannel, DEFAULT_MODEL, Settings};

/// A printer of the device table on USB (FR-USB-01, FR-EXT-02 `--list-connected-usb`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectedPrinter {
    /// Model name.
    pub name: &'static str,
    /// USB bus; 0 on Windows (FR-PLT-01).
    pub bus: u8,
    /// Device address.
    pub address: u8,
    /// Serial number, if the device has one.
    pub serial: Option<String>,
    /// In P-Lite mode (`FLAG_PLITE`).
    pub plite: bool,
    /// Different raster transfer (`FLAG_UNSUP_RASTER`).
    pub unsupported: bool,
    /// USB vendor and product ID (FR-EXT-19).
    pub usb_id: (u16, u16),
    /// Whether this user may use the device node (Linux, FR-EXT-19); `None` where not checked.
    pub access: Option<bool>,
}

impl ConnectedPrinter {
    fn new(device: &DeviceInfo, usb: &UsbDeviceInfo) -> Self {
        Self {
            name: device.name,
            bus: usb.bus,
            address: usb.address,
            serial: usb.serial.clone(),
            plite: device.flags.contains(DeviceFlags::PLITE),
            unsupported: device.flags.contains(DeviceFlags::UNSUP_RASTER),
            usb_id: (usb.vendor_id, usb.product_id),
            access: usb.access,
        }
    }
}

/// The printers of the device table on USB, in the order of the enumeration
/// (`--list-connected-usb`, FR-EXT-02).
///
/// # Errors
/// [`PrinterError::Enumerate`] if the enumeration failed.
pub fn list_connected(
    discovery: &mut dyn DeviceDiscovery,
) -> Result<Vec<ConnectedPrinter>, PrinterError> {
    let devices = discovery.devices().map_err(PrinterError::Enumerate)?;
    Ok(devices
        .iter()
        .filter_map(|usb| {
            find_by_usb_id(usb.vendor_id, usb.product_id)
                .map(|device| ConnectedPrinter::new(device, usb))
        })
        .collect())
}

/// How long the list of the paired devices may take (Q-230 (6)).
const PAIRED_LIMIT: Duration = Duration::from_secs(2);

/// The paired printers (`--list-bluetooth`, FR-EXT-14): the devices whose name starts with a model
/// of the device table; does not connect to them.
///
/// # Errors
/// [`PrinterError::ListPaired`] if the devices cannot be listed, [`PrinterError::NoPairedPrinter`]
/// if there is no printer among them.
pub fn list_paired(
    connector: &mut dyn BluetoothConnector,
) -> Result<Vec<PairedDevice>, PrinterError> {
    list_paired_within(connector, PAIRED_LIMIT)
}

/// [`list_paired`] that gives up after `limit`, for the shell completion (FR-EXT-12).
///
/// # Errors
/// As [`list_paired`].
pub fn list_paired_within(
    connector: &mut dyn BluetoothConnector,
    limit: Duration,
) -> Result<Vec<PairedDevice>, PrinterError> {
    let mut devices = connector.paired(limit).map_err(PrinterError::ListPaired)?;
    devices.retain(|device| model_of_bluetooth_name(&device.name).is_some());
    if devices.is_empty() {
        return Err(PrinterError::NoPairedPrinter);
    }
    Ok(devices)
}

/// The state of every printer of `--list-bluetooth -v` from BlueZ, without connecting to it
/// (FR-EXT-19); `None` for one whose state cannot be read. Each query gives up after the limit
/// of the list (Q-230 (6)).
pub fn paired_states(
    connector: &mut dyn BluetoothConnector,
    printers: &[PairedDevice],
) -> Vec<Option<PairedState>> {
    printers
        .iter()
        .map(|printer| connector.paired_state(&printer.address, PAIRED_LIMIT).ok())
        .collect()
}

/// Connects to the printer on the given RFCOMM channel or searches it (FR-BT-01, FR-BT-03);
/// returns the channel used as well.
pub(super) fn open_rfcomm(
    devices: &mut Devices<'_>,
    (address, model): (String, &'static DeviceInfo),
    channel: BtChannel,
    settings: &Settings,
    debug: &RefCell<Vec<String>>,
    reporter: &mut dyn Reporter,
) -> Result<(DeviceInfo, Box<dyn Transport>, u32), PrinterError> {
    match channel {
        BtChannel::Fixed(channel) => {
            let (device, transport) =
                open_bluetooth(devices.bluetooth, &address, channel, model, reporter)?;
            Ok((device, transport, channel))
        }
        BtChannel::Auto => {
            let probe = Probe {
                clock: devices.clock,
                debug,
                enabled: settings.debug,
                timeout_s: settings.status_timeout(model),
            };
            let (channel, transport) =
                search_channel(devices.bluetooth, &address, model, &probe, reporter)?;
            Ok((*model, transport, channel))
        }
    }
}

/// Address and device profile of the Bluetooth printer (FR-BT-02); with `auto` those of the only
/// paired printer, where a `model` given takes precedence over its name (FR-EXT-16).
pub(super) fn bluetooth_printer(
    connector: &mut dyn BluetoothConnector,
    address: &BtAddress,
    model: Option<&'static DeviceInfo>,
) -> Result<(String, &'static DeviceInfo), PrinterError> {
    let (address, name) = match address {
        BtAddress::Fixed(address) => (address.clone(), DEFAULT_MODEL),
        BtAddress::Auto => {
            let printers = list_paired(connector)?;
            let [printer] = printers.as_slice() else {
                return Err(PrinterError::SeveralPairedPrinters(printers));
            };
            let name = model_of_bluetooth_name(&printer.name).unwrap_or(DEFAULT_MODEL);
            (printer.address.clone(), name)
        }
    };
    // `None`: a model that cannot be printed with
    let model = model.or_else(|| find_by_name(name));
    Ok((address, model.ok_or(PrinterError::UnsupportedRaster)?))
}

/// Whether `serial` matches the device; ASCII case is ignored (Windows writes the instance ID
/// in lower case into the device path, FR-EXT-02).
fn serial_matches(usb: &UsbDeviceInfo, serial: &str) -> bool {
    usb.serial
        .as_deref()
        .is_some_and(|own| own.eq_ignore_ascii_case(serial))
}

/// Finds the first device of the table (FR-USB-01), with `--usb-serial` the first one with this
/// serial number (FR-EXT-02), and opens it.
pub(super) fn open_usb(
    discovery: &mut dyn DeviceDiscovery,
    serial: Option<&str>,
    reporter: &mut dyn Reporter,
) -> Result<(DeviceInfo, Box<dyn Transport>), PrinterError> {
    let devices = discovery.devices().map_err(PrinterError::Enumerate)?;
    for usb in devices {
        let Some(device) = find_by_usb_id(usb.vendor_id, usb.product_id) else {
            continue;
        };
        reporter.report(Event::Found(ConnectedPrinter::new(device, &usb)));
        // Before the P-Lite and unsupported checks, as C (Q-112 (3)).
        if serial.is_some_and(|serial| !serial_matches(&usb, serial)) {
            continue;
        }
        if device.flags.contains(DeviceFlags::PLITE) {
            return Err(PrinterError::PLite);
        }
        if device.flags.contains(DeviceFlags::UNSUP_RASTER) {
            return Err(PrinterError::UnsupportedRaster);
        }
        let transport = discovery.open(&usb).map_err(|error| PrinterError::Open {
            name: device.name,
            error,
        })?;
        return Ok((*device, transport));
    }
    Err(serial.map_or(PrinterError::NotFound, |serial| {
        PrinterError::SerialNotFound(serial.to_owned())
    }))
}

/// Connects over RFCOMM with the device profile of `--model` (FR-BT-01, FR-BT-02).
fn open_bluetooth(
    connector: &mut dyn BluetoothConnector,
    address: &str,
    channel: u32,
    model: &'static DeviceInfo,
    reporter: &mut dyn Reporter,
) -> Result<(DeviceInfo, Box<dyn Transport>), PrinterError> {
    report_untested(model, reporter);
    reporter.report(Event::Connecting {
        address: address.to_owned(),
        channel,
    });
    let connect_error = |error| PrinterError::Connect {
        address: address.to_owned(),
        channel,
        error,
    };
    let rfcomm_channel = u8::try_from(channel).map_err(|_| {
        connect_error(TransportError::Io(format!(
            "invalid RFCOMM channel {channel}"
        )))
    })?;
    let transport = connector
        .connect(address, rfcomm_channel)
        .map_err(connect_error)?;
    Ok((*model, transport))
}

/// What a channel probe needs besides the connector (FR-BT-03).
struct Probe<'a> {
    clock: &'a dyn Clock,
    debug: &'a RefCell<Vec<String>>,
    enabled: bool,
    timeout_s: u32,
}

/// `-N auto` (FR-BT-03): tries channels 1–30 until one answers the status request (init and
/// `ESC i S` as in the normal run) and returns it with its open connection. A refused connection,
/// a missing or invalid status go on to the next channel (Q-81); any other connection error
/// stops. Each channel waits at least 1 s, also with `--timeout 0` (Q-80).
fn search_channel(
    connector: &mut dyn BluetoothConnector,
    address: &str,
    model: &'static DeviceInfo,
    probe: &Probe<'_>,
    reporter: &mut dyn Reporter,
) -> Result<(u32, Box<dyn Transport>), PrinterError> {
    report_untested(model, reporter);
    let timeout_s = probe.timeout_s.max(1);
    for rfcomm_channel in AUTO_BT_CHANNELS {
        let channel = u32::from(rfcomm_channel);
        reporter.report(Event::Connecting {
            address: address.to_owned(),
            channel,
        });
        let mut transport = match connector.connect(address, rfcomm_channel) {
            Ok(transport) => transport,
            Err(TransportError::Refused(_)) => continue,
            Err(error) => {
                return Err(PrinterError::Connect {
                    address: address.to_owned(),
                    channel,
                    error,
                });
            }
        };
        let answered = {
            let mut observer = DebugSink {
                lines: probe.debug,
                enabled: probe.enabled,
            };
            let (mut session, _) =
                Session::start(transport.as_mut(), probe.clock, &mut observer, *model);
            session.request_status(timeout_s).is_ok()
        };
        flush(reporter, probe.debug);
        if answered {
            reporter.report(Event::FoundChannel(channel));
            return Ok((channel, transport));
        }
        let _ = transport.close();
    }
    Err(PrinterError::NoChannel)
}

/// Warning for Bluetooth models other than the tested one (FR-BT-02).
fn report_untested(model: &DeviceInfo, reporter: &mut dyn Reporter) {
    if model.name != TESTED_BLUETOOTH_MODEL {
        reporter.report(Event::UntestedBluetoothModel(model.name));
    }
}

pub(super) fn open_bluetooth_port(
    connector: &mut dyn BluetoothConnector,
    port: &str,
    model: &'static DeviceInfo,
    reporter: &mut dyn Reporter,
) -> Result<(DeviceInfo, Box<dyn Transport>), PrinterError> {
    report_untested(model, reporter);
    reporter.report(Event::ConnectingPort(port.to_owned()));
    let failed = |error| PrinterError::OpenPort {
        port: port.to_owned(),
        error,
    };
    if is_incoming_port(connector, port) {
        return Err(failed(TransportError::Io(
            "incoming port, use the outgoing port".to_owned(),
        )));
    }
    let transport = connector.open_port(port).map_err(failed)?;
    Ok((*model, transport))
}

/// Windows accepts no data on the incoming port of a paired printer, so every write would wait
/// for its timeout (Q-164). `COM4` and `\\.\COM4` are the same port. If the ports cannot be
/// listed, opening the port decides.
fn is_incoming_port(connector: &mut dyn BluetoothConnector, port: &str) -> bool {
    let name = port.strip_prefix(r"\\.\").unwrap_or(port);
    connector.ports().is_ok_and(|ports| {
        ports.iter().any(|known| {
            known.kind == SerialPortKind::BluetoothIncoming && known.name.eq_ignore_ascii_case(name)
        })
    })
}

/// The only model tested over Bluetooth (FR-BT-02).
const TESTED_BLUETOOTH_MODEL: &str = "PT-P710BT";
