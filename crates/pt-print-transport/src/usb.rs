// SPDX-License-Identifier: GPL-3.0-only
//! USB transport with `nusb` (FR-USB-01, Ref. appendix A; ADR 0003).
//!
//! Interface 0; an active kernel driver (`usblp`) is detached before the interface is claimed.
//! Bulk-OUT endpoint `0x02` for data, bulk-IN `0x81` for the status. Writes have no timeout; the
//! USB stack splits them into packets of the endpoint's maximum size (64 bytes per Ref. appendix A,
//! E21). A read requests one maximum-size packet and returns what arrives within the timeout.
//!
//! Not covered by automatic tests (needs hardware); see `docs/device-tests.md`.

use std::time::Duration;

use nusb::MaybeFuture as _;
use nusb::transfer::{Buffer, Bulk, In, Out, TransferError};

use crate::{DeviceDiscovery, Transport, TransportError, UsbDeviceInfo};

/// Interface of the printer.
const INTERFACE: u8 = 0;
/// Bulk-OUT endpoint (data).
const ENDPOINT_OUT: u8 = 0x02;
/// Bulk-IN endpoint (status).
const ENDPOINT_IN: u8 = 0x81;
/// How long one wait for a write lasts before waiting again (writes have no timeout).
const WRITE_WAIT: Duration = Duration::from_secs(1);

/// USB devices of the system (FR-USB-01).
#[derive(Debug)]
pub struct UsbDiscovery {
    vendor_id: u16,
    devices: Vec<nusb::DeviceInfo>,
}

impl UsbDiscovery {
    /// Creates the discovery; nothing is enumerated until [`DeviceDiscovery::devices`]. Only for
    /// devices of `vendor_id` it is checked whether this user may use them.
    pub fn new(vendor_id: u16) -> Self {
        Self {
            vendor_id,
            devices: Vec::new(),
        }
    }
}

/// Bus number of a device (FR-USB-01).
#[cfg(not(target_os = "macos"))]
fn bus_number(device: &nusb::DeviceInfo) -> u8 {
    device.busnum()
}

/// Bus number of a device: macOS has it in the top byte of `location_id`, as `libusb`.
#[cfg(target_os = "macos")]
fn bus_number(device: &nusb::DeviceInfo) -> u8 {
    device.location_id().to_be_bytes()[0]
}

/// Whether this user may read and write the device node `/dev/bus/usb/<bus>/<device>` of a
/// device of `vendor_id`, with `access(2)`, which counts groups and the ACLs of `uaccess` (FR-EXT-19).
/// `None` for other devices and if the node cannot be checked.
#[cfg(target_os = "linux")]
fn access(device: &nusb::DeviceInfo, vendor_id: u16) -> Option<bool> {
    if device.vendor_id() != vendor_id {
        return None;
    }
    node_access(std::path::Path::new(&format!(
        "/dev/bus/usb/{:03}/{:03}",
        device.busnum(),
        device.device_address()
    )))
}

/// `access(2)` for reading and writing: `Some(false)` if denied, `None` on other errors such as a
/// missing node.
#[cfg(target_os = "linux")]
fn node_access(node: &std::path::Path) -> Option<bool> {
    use nix::errno::Errno;
    use nix::unistd::{AccessFlags, access};
    match access(node, AccessFlags::R_OK | AccessFlags::W_OK) {
        Ok(()) => Some(true),
        Err(Errno::EACCES | Errno::EPERM) => Some(false),
        Err(_) => None,
    }
}

/// Not checked on macOS (FR-EXT-19).
#[cfg(target_os = "macos")]
fn access(_device: &nusb::DeviceInfo, _vendor_id: u16) -> Option<bool> {
    None
}

fn open_error(error: &nusb::Error) -> TransportError {
    match error.kind() {
        nusb::ErrorKind::PermissionDenied => TransportError::PermissionDenied(error.to_string()),
        nusb::ErrorKind::NotFound => TransportError::NotFound,
        nusb::ErrorKind::Disconnected => TransportError::Disconnected,
        _ => TransportError::Io(error.to_string()),
    }
}

fn transfer_error(error: TransferError) -> TransportError {
    match error {
        TransferError::Cancelled => TransportError::Timeout,
        TransferError::Disconnected => TransportError::Disconnected,
        other => TransportError::Io(other.to_string()),
    }
}

impl DeviceDiscovery for UsbDiscovery {
    fn devices(&mut self) -> Result<Vec<UsbDeviceInfo>, TransportError> {
        self.devices = nusb::list_devices()
            .wait()
            .map_err(|e| open_error(&e))?
            .collect();
        Ok(self
            .devices
            .iter()
            .map(|device| UsbDeviceInfo {
                vendor_id: device.vendor_id(),
                product_id: device.product_id(),
                bus: bus_number(device),
                address: device.device_address(),
                // Linux: sysfs, macOS: IOKit; cached by the enumeration (FR-EXT-02).
                serial: device.serial_number().map(str::to_owned),
                access: access(device, self.vendor_id),
            })
            .collect())
    }

    fn open(&mut self, wanted: &UsbDeviceInfo) -> Result<Box<dyn Transport>, TransportError> {
        let info = self
            .devices
            .iter()
            .find(|device| {
                bus_number(device) == wanted.bus && device.device_address() == wanted.address
            })
            .ok_or(TransportError::NotFound)?;
        let device = info.open().wait().map_err(|e| open_error(&e))?;
        let interface = device
            .detach_and_claim_interface(INTERFACE)
            .wait()
            .map_err(|e| open_error(&e))?;
        let out = interface
            .endpoint::<Bulk, Out>(ENDPOINT_OUT)
            .map_err(|e| open_error(&e))?;
        let input = interface
            .endpoint::<Bulk, In>(ENDPOINT_IN)
            .map_err(|e| open_error(&e))?;
        Ok(Box::new(UsbTransport { out, input }))
    }
}

/// An open, claimed printer interface. The endpoints keep the interface claimed; dropping the
/// transport releases it.
struct UsbTransport {
    out: nusb::Endpoint<Bulk, Out>,
    input: nusb::Endpoint<Bulk, In>,
}

impl Transport for UsbTransport {
    fn write(&mut self, data: &[u8]) -> Result<(), TransportError> {
        self.out.submit(Buffer::from(data.to_vec()));
        let completion = loop {
            if let Some(completion) = self.out.wait_next_complete(WRITE_WAIT) {
                break completion;
            }
        };
        let sent = completion.buffer.len();
        completion.status.map_err(transfer_error)?;
        if sent == data.len() {
            Ok(())
        } else {
            Err(TransportError::Io(format!(
                "could send only {sent} of {} bytes",
                data.len()
            )))
        }
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, TransportError> {
        let completion = self
            .input
            .transfer_blocking(Buffer::new(self.input.max_packet_size()), timeout);
        completion.status.map_err(transfer_error)?;
        let data = completion.buffer.into_vec();
        if data.is_empty() {
            return Err(TransportError::Timeout);
        }
        let count = data.len().min(buf.len());
        buf[..count].copy_from_slice(&data[..count]);
        Ok(count)
    }

    fn close(&mut self) -> Result<(), TransportError> {
        // Releasing the interface happens when the transport is dropped.
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::node_access;

    /// FR-EXT-19: read and write access, denied, and a missing node.
    #[test]
    fn fr_ext_19_node_access() {
        let dir = std::env::temp_dir().join(format!("pt-print-access-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let node = dir.join("007");
        std::fs::write(&node, b"").unwrap();
        assert_eq!(node_access(&node), Some(true));
        std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o400)).unwrap();
        // root may write anyway
        if std::fs::OpenOptions::new().write(true).open(&node).is_err() {
            assert_eq!(node_access(&node), Some(false));
        }
        assert_eq!(node_access(&dir.join("008")), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
