// SPDX-License-Identifier: GPL-3.0-only
//! Windows device names without system calls, so they are tested on every platform (FR-PLT-01).
#![cfg_attr(not(windows), allow(dead_code))]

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
}
