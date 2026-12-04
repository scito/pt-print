//! Windows device names without system calls, so they are tested on every platform (FA-PLT-01,
//! FA-PLT-02).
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

/// The file name of a serial port: `COM5` becomes `\\.\COM5` (required from `COM10` on); a name
/// that already starts with `\\` is kept.
#[cfg_attr(not(feature = "bluetooth"), allow(dead_code))]
pub fn com_port_path(port: &str) -> String {
    if port.starts_with(r"\\") {
        port.to_owned()
    } else {
        format!(r"\\.\{port}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fa_plt_01_usb_ids_from_interface_path() {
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
    fn fa_plt_02_com_port_path() {
        assert_eq!(com_port_path("COM5"), r"\\.\COM5");
        assert_eq!(com_port_path("COM12"), r"\\.\COM12");
        assert_eq!(com_port_path(r"\\.\COM12"), r"\\.\COM12");
    }
}
