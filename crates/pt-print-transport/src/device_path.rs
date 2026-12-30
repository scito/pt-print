// SPDX-License-Identifier: GPL-3.0-only
//! Windows device names without system calls, so they are tested on every platform (FR-PLT-01,
//! FR-PLT-02).
#![cfg_attr(not(windows), allow(dead_code))]

use crate::SerialPortKind;

/// Vendor and product ID from a USB device interface path such as
/// `\\?\usb#vid_04f9&pid_2061#000f1z401370#{28d78fad-5a12-11d1-ae5b-0000f803a8c2}`.
pub fn usb_ids(path: &str) -> Option<(u16, u16)> {
    let lower = path.to_ascii_lowercase();
    let hex = |key: &str| {
        let start = lower.find(key)? + key.len();
        let digits = lower.get(start..start + 4)?;
        u16::from_str_radix(digits, 16).ok()
    };
    Some((hex("vid_")?, hex("pid_")?))
}

/// The serial number from a USB device interface path: the instance ID between the IDs and the
/// interface GUID (`000f1z401370` above). Windows generates an instance ID with `&` for devices
/// without a serial number (`7&1a2b3c4d&0&1`); those give `None` (FR-EXT-02, FR-PLT-01).
pub fn usb_serial(path: &str) -> Option<String> {
    let instance = path.split('#').nth(2)?;
    (!instance.is_empty() && !instance.contains('&') && !instance.starts_with('{'))
        .then(|| instance.to_owned())
}

/// A serial port as Windows knows it (Q-163, FR-EXT-19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemPort {
    /// `COM5`.
    pub name: String,
    /// The kind from the device instance ID.
    pub kind: SerialPortKind,
    /// The address of the paired device of an outgoing port.
    pub address: Option<String>,
}

/// The kind of a serial port from its device instance ID (Q-163). Bluetooth ports have the
/// enumerator `BTHENUM`; the last part holds the address of the remote device before `_`, which is
/// zero for an incoming port:
/// `BTHENUM\{00001101-…}_VID&00010755_PID&0201\9&1A2B3C4D&0&EC7949001122_C00000000`.
pub fn serial_port_kind(instance_id: &str) -> SerialPortKind {
    let upper = instance_id.to_ascii_uppercase();
    let Some(device) = upper.strip_prefix(r"BTHENUM\") else {
        return SerialPortKind::Other;
    };
    match remote_address(device) {
        None => SerialPortKind::Bluetooth,
        Some("000000000000") => SerialPortKind::BluetoothIncoming,
        Some(_) => SerialPortKind::BluetoothOutgoing,
    }
}

/// The address of the paired device of an outgoing Bluetooth port from its device instance ID
/// (above: `EC:79:49:00:11:22`); `None` for other ports (FR-EXT-19).
pub fn bluetooth_address(instance_id: &str) -> Option<String> {
    if serial_port_kind(instance_id) != SerialPortKind::BluetoothOutgoing {
        return None;
    }
    let upper = instance_id.to_ascii_uppercase();
    let digits = remote_address(&upper)?.as_bytes();
    let pairs: Vec<&str> = digits
        .chunks(2)
        .map(|pair| std::str::from_utf8(pair).unwrap_or_default())
        .collect();
    Some(pairs.join(":"))
}

/// The 12 hex digits of the remote address in the last part of a Bluetooth instance ID.
fn remote_address(device: &str) -> Option<&str> {
    device
        .rsplit(['\\', '&'])
        .next()
        .and_then(|last| last.split('_').next())
        .filter(|address| address.len() == 12 && address.chars().all(|c| c.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_plt_01_usb_ids_from_interface_path() {
        assert_eq!(
            usb_ids(
                r"\\?\usb#vid_04f9&pid_2061#000f1z401370#{28d78fad-5a12-11d1-ae5b-0000f803a8c2}"
            ),
            Some((0x04f9, 0x2061))
        );
        assert_eq!(
            usb_ids(r"\\?\USB#VID_04F9&PID_20DF&MI_00#7&1#{28d78fad}"),
            Some((0x04f9, 0x20df))
        );
        assert_eq!(usb_ids(r"\\?\usb#vid_04f9#x"), None);
        assert_eq!(usb_ids(r"\\?\usb#vid_zz12&pid_2061"), None);
        assert_eq!(usb_ids("vid_04f"), None);
    }

    #[test]
    fn fr_ext_02_serial_from_interface_path() {
        assert_eq!(
            usb_serial(
                r"\\?\usb#vid_04f9&pid_2061#000f1z401370#{28d78fad-5a12-11d1-ae5b-0000f803a8c2}"
            )
            .as_deref(),
            Some("000f1z401370")
        );
        assert_eq!(
            usb_serial(r"\\?\USB#VID_04F9&PID_20DF&MI_00#7&1a2b&0&0000#{28d78fad}"),
            None
        );
        assert_eq!(usb_serial(r"\\?\usb#vid_04f9&pid_2061#{28d78fad}"), None);
        assert_eq!(usb_serial(r"\\?\usb#vid_04f9&pid_2061##{28d78fad}"), None);
    }

    /// The IDs of the paired PT-P710BT from the device test P9b (address changed).
    #[test]
    fn q_163_serial_port_kind_from_instance_id() {
        let spp = r"BTHENUM\{00001101-0000-1000-8000-00805F9B34FB}";
        for (id, kind) in [
            (
                format!(r"{spp}_VID&00010755_PID&0201\9&259C059B&0&EC7949001122_C00000000"),
                SerialPortKind::BluetoothOutgoing,
            ),
            (
                format!(r"{spp}_LOCALMFG&0000\9&259C059B&0&000000000000_00000010"),
                SerialPortKind::BluetoothIncoming,
            ),
            (
                format!(r"{spp}_LOCALMFG&0000\9&259C059B&0&0000"),
                SerialPortKind::Bluetooth,
            ),
            (
                r"bthenum\{00001101}\9&1&0&ec7949001122_c00000000".to_owned(),
                SerialPortKind::BluetoothOutgoing,
            ),
            (r"BTHENUM\".to_owned(), SerialPortKind::Bluetooth),
            (
                r"USB\VID_0403&PID_6001\A50285BI".to_owned(),
                SerialPortKind::Other,
            ),
            (r"ACPI\PNP0501\1".to_owned(), SerialPortKind::Other),
            (String::new(), SerialPortKind::Other),
        ] {
            assert_eq!(serial_port_kind(&id), kind, "{id}");
        }
    }

    #[test]
    fn fr_ext_19_bluetooth_address_from_instance_id() {
        let spp = r"BTHENUM\{00001101-0000-1000-8000-00805F9B34FB}";
        assert_eq!(
            bluetooth_address(&format!(
                r"{spp}_VID&00010755_PID&0201\9&259C059B&0&EC7949001122_C00000000"
            ))
            .as_deref(),
            Some("EC:79:49:00:11:22")
        );
        assert_eq!(
            bluetooth_address(r"bthenum\{00001101}\9&1&0&ec79490011aa_c00000000").as_deref(),
            Some("EC:79:49:00:11:AA")
        );
        for id in [
            format!(r"{spp}_LOCALMFG&0000\9&259C059B&0&000000000000_00000010"),
            format!(r"{spp}_LOCALMFG&0000\9&259C059B&0&0000"),
            r"USB\VID_0403&PID_6001\A50285BI".to_owned(),
            String::new(),
        ] {
            assert_eq!(bluetooth_address(&id), None, "{id}");
        }
    }
}
