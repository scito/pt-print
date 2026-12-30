// SPDX-License-Identifier: GPL-3.0-only
//! Windows: USB printers through the system driver `usbprint` (FR-PLT-01, Q-31, Q-75, ADR 0012).
//! Bluetooth serial ports (`COM5`) are opened with `serialport` in [`crate::serial`] (ADR 0014);
//! [`bluetooth_ports`] only finds out which ports belong to Bluetooth (Q-163).
//!
//! Windows binds Brother printers to `usbprint`, so `nusb` (`WinUSB`) cannot open them without a
//! driver change. Instead the printer is found as a device interface
//! `GUID_DEVINTERFACE_USBPRINT` and opened with `CreateFileW`; status replies are read with
//! `ReadFile`.
//!
//! This is the only module of `pt-print` with `unsafe` (NFR-05): calls of the Win32 API through
//! `windows-sys`. Every `unsafe` block states why it is sound. Not covered by automatic tests
//! (needs Windows and hardware); see `docs/device-tests.md`. Path parsing is tested in
//! [`crate::device_path`], the stream handling in [`crate::stream`].
#![allow(unsafe_code)]

use std::ffi::OsStr;
use std::io;
use std::mem::{offset_of, size_of};
use std::os::windows::ffi::OsStrExt as _;
use std::ptr;
use std::time::{Duration, Instant};

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    DICS_FLAG_GLOBAL, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, DIREG_DEV, GUID_DEVCLASS_PORTS,
    HDEVINFO, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA,
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiEnumDeviceInterfaces,
    SetupDiGetClassDevsW, SetupDiGetDeviceInstanceIdW, SetupDiGetDeviceInterfaceDetailW,
    SetupDiOpenDevRegKey,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_DEVICE_NOT_CONNECTED, ERROR_FILE_NOT_FOUND,
    ERROR_IO_PENDING, ERROR_NO_MORE_ITEMS, ERROR_OPERATION_ABORTED, ERROR_PATH_NOT_FOUND,
    GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_TIMEOUT,
    WIN32_ERROR,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_MODE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING, ReadFile, WriteFile,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Registry::{
    HKEY, KEY_QUERY_VALUE, RRF_RT_REG_SZ, RegCloseKey, RegGetValueW,
};
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
use windows_sys::core::GUID;

use crate::device_path::{SystemPort, bluetooth_address, serial_port_kind, usb_ids, usb_serial};
use crate::stream::ByteStream;
use crate::{DeviceDiscovery, SerialPortKind, Transport, TransportError, UsbDeviceInfo};

/// Device interface class of `usbprint` (`usbprint.h`).
static GUID_DEVINTERFACE_USBPRINT: GUID =
    GUID::from_u128(0x28d7_8fad_5a12_11d1_ae5b_0000_f803_a8c2);

/// Pause between two reads that returned no bytes.
const POLL: Duration = Duration::from_millis(10);

fn last_error() -> WIN32_ERROR {
    // SAFETY: reads the calling thread's last error code; no arguments.
    unsafe { GetLastError() }
}

fn os_error(code: WIN32_ERROR) -> TransportError {
    let text = io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(i32::MAX)).to_string();
    match code {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => TransportError::NotFound,
        ERROR_ACCESS_DENIED => TransportError::PermissionDenied(text),
        ERROR_DEVICE_NOT_CONNECTED => TransportError::Disconnected,
        _ => TransportError::Io(text),
    }
}

/// A kernel handle, closed when dropped.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle was returned valid by `CreateFileW` or `CreateEventW` and is closed
        // only here.
        unsafe { CloseHandle(self.0) };
    }
}

/// Opens a device file for overlapped reading and writing.
fn open_file(path: &str, share: FILE_SHARE_MODE) -> Result<Handle, TransportError> {
    let wide: Vec<u16> = OsStr::new(path).encode_wide().chain(Some(0)).collect();
    // SAFETY: `wide` is NUL-terminated UTF-16 and outlives the call; no security attributes and
    // no template (null).
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            share,
            ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(os_error(last_error()));
    }
    Ok(Handle(handle))
}

/// An open device with overlapped I/O: reads with a timeout, writes without.
struct Device {
    file: Handle,
    /// Manual-reset event of the running operation.
    event: Handle,
}

impl Device {
    fn new(file: Handle) -> Result<Self, TransportError> {
        // SAFETY: no attributes and no name: an unnamed manual-reset event, initially not set.
        let event = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
        if event.is_null() {
            return Err(os_error(last_error()));
        }
        Ok(Self {
            file,
            event: Handle(event),
        })
    }

    fn overlapped(&self) -> OVERLAPPED {
        OVERLAPPED {
            hEvent: self.event.0,
            ..OVERLAPPED::default()
        }
    }

    /// Waits for an operation started with `ReadFile`/`WriteFile` (`started` is their result)
    /// at most `timeout` (`None`: no limit), cancels it on timeout, and returns the number of
    /// bytes transferred. Returns only after the operation has ended, so the caller's buffer and
    /// `overlapped` may be freed afterwards.
    fn complete(
        &self,
        started: i32,
        overlapped: *mut OVERLAPPED,
        timeout: Option<Duration>,
    ) -> Result<u32, TransportError> {
        if started == 0 {
            let code = last_error();
            if code != ERROR_IO_PENDING {
                return Err(os_error(code));
            }
        }
        let millis = timeout.map_or(INFINITE, |timeout| {
            u32::try_from(timeout.as_millis()).map_or(INFINITE - 1, |ms| ms.min(INFINITE - 1))
        });
        // SAFETY: the event handle is valid as long as `self`.
        let waited = unsafe { WaitForSingleObject(self.event.0, millis) };
        if waited == WAIT_TIMEOUT {
            // SAFETY: cancels only the operation of `overlapped`, which is still alive; a failure
            // (already completed) is harmless.
            unsafe { CancelIoEx(self.file.0, overlapped) };
        }
        let mut count = 0u32;
        // SAFETY: `overlapped` belongs to an operation on this file; `bWait = TRUE` blocks until
        // the operation has ended, so neither the buffer nor `overlapped` is used afterwards.
        let done = unsafe { GetOverlappedResult(self.file.0, overlapped, &raw mut count, 1) };
        if done == 0 {
            let code = last_error();
            return Err(if code == ERROR_OPERATION_ABORTED {
                TransportError::Timeout
            } else {
                os_error(code)
            });
        }
        Ok(count)
    }

    fn write_all(&self, mut data: &[u8]) -> Result<(), TransportError> {
        while !data.is_empty() {
            let len = u32::try_from(data.len()).unwrap_or(u32::MAX);
            let mut overlapped = self.overlapped();
            let pointer = &raw mut overlapped;
            // SAFETY: `data` holds `len` bytes; `data` and `overlapped` outlive the operation
            // because `complete` returns only after it has ended.
            let started =
                unsafe { WriteFile(self.file.0, data.as_ptr(), len, ptr::null_mut(), pointer) };
            let count = self.complete(started, pointer, None)?;
            if count == 0 {
                return Err(TransportError::Io("no bytes written".to_owned()));
            }
            data = data
                .get(usize::try_from(count).unwrap_or(usize::MAX)..)
                .unwrap_or_default();
        }
        Ok(())
    }

    /// Reads what arrives within `timeout` (at least one byte). `usbprint` may finish a read
    /// with 0 bytes when nothing is there; then it is tried again.
    fn read_some(&self, buf: &mut [u8], timeout: Duration) -> Result<usize, TransportError> {
        let deadline = Instant::now() + timeout;
        let len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let mut overlapped = self.overlapped();
            let pointer = &raw mut overlapped;
            // SAFETY: `buf` holds at least `len` writable bytes; `buf` and `overlapped` outlive the
            // operation because `complete` returns only after it has ended.
            let started =
                unsafe { ReadFile(self.file.0, buf.as_mut_ptr(), len, ptr::null_mut(), pointer) };
            let count = self.complete(started, pointer, Some(remaining))?;
            if count > 0 {
                return Ok(usize::try_from(count).unwrap_or(usize::MAX));
            }
            if remaining.is_zero() {
                return Err(TransportError::Timeout);
            }
            std::thread::sleep(POLL.min(remaining));
        }
    }
}

/// A printer opened through `usbprint` (FR-PLT-01).
struct UsbPrint(Device);

impl Transport for UsbPrint {
    fn write(&mut self, data: &[u8]) -> Result<(), TransportError> {
        self.0.write_all(data)
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, TransportError> {
        self.0.read_some(buf, timeout)
    }

    fn close(&mut self) -> Result<(), TransportError> {
        // Closed when dropped.
        Ok(())
    }
}

impl ByteStream for Device {
    fn write_all(&mut self, data: &[u8]) -> Result<(), TransportError> {
        Self::write_all(self, data)
    }

    fn read_some(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize, TransportError> {
        Self::read_some(self, buf, timeout)
    }

    fn shutdown(&mut self) -> Result<(), TransportError> {
        // Closed when dropped.
        Ok(())
    }
}

/// A device information set of `SetupAPI`, destroyed when dropped.
struct DeviceInfoSet(HDEVINFO);

impl Drop for DeviceInfoSet {
    fn drop(&mut self) {
        // SAFETY: the set was returned valid by `SetupDiGetClassDevsW` and is destroyed only here.
        unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

/// The paths of all present `usbprint` device interfaces.
fn interface_paths() -> Result<Vec<String>, TransportError> {
    // SAFETY: the GUID is a constant that outlives the call; no enumerator and no window.
    let set = unsafe {
        SetupDiGetClassDevsW(
            &raw const GUID_DEVINTERFACE_USBPRINT,
            ptr::null(),
            ptr::null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    };
    if set == -1 {
        return Err(os_error(last_error()));
    }
    let set = DeviceInfoSet(set);
    let mut paths = Vec::new();
    for index in 0.. {
        let mut data = SP_DEVICE_INTERFACE_DATA {
            cbSize: u32::try_from(size_of::<SP_DEVICE_INTERFACE_DATA>()).unwrap_or(u32::MAX),
            ..SP_DEVICE_INTERFACE_DATA::default()
        };
        // SAFETY: `set` is valid; `data` is initialized with its size as the API requires.
        let found = unsafe {
            SetupDiEnumDeviceInterfaces(
                set.0,
                ptr::null(),
                &raw const GUID_DEVINTERFACE_USBPRINT,
                index,
                &raw mut data,
            )
        };
        if found == 0 {
            let code = last_error();
            if code == ERROR_NO_MORE_ITEMS {
                break;
            }
            return Err(os_error(code));
        }
        if let Some(path) = interface_path(&set, &data) {
            paths.push(path);
        }
    }
    Ok(paths)
}

/// The device path of one interface; `None` if it cannot be read.
fn interface_path(set: &DeviceInfoSet, data: &SP_DEVICE_INTERFACE_DATA) -> Option<String> {
    let mut required = 0u32;
    // SAFETY: asks only for the size (no buffer, size 0); `set` and `data` are valid.
    unsafe {
        SetupDiGetDeviceInterfaceDetailW(
            set.0,
            data,
            ptr::null_mut(),
            0,
            &raw mut required,
            ptr::null_mut(),
        )
    };
    let header = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
    let size = usize::try_from(required).ok()?.max(header);
    // `u32` elements: aligned for the structure (`cbSize: u32`, then UTF-16).
    let mut buffer = vec![0u32; size.div_ceil(size_of::<u32>())];
    let detail = buffer
        .as_mut_ptr()
        .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
    let header = u32::try_from(header).ok()?;
    // SAFETY: `detail` points to at least `header` writable, suitably aligned bytes; `cbSize` is
    // the size of the fixed part, as the API requires.
    unsafe { (*detail).cbSize = header };
    // SAFETY: `detail` points to `size` writable bytes, `set` and `data` are valid.
    let read = unsafe {
        SetupDiGetDeviceInterfaceDetailW(
            set.0,
            data,
            detail,
            u32::try_from(size).ok()?,
            ptr::null_mut(),
            ptr::null_mut(),
        )
    };
    if read == 0 {
        return None;
    }
    let start = offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath) / size_of::<u16>();
    // SAFETY: the buffer of `u32` is reinterpreted as twice as many initialized `u16` values.
    let units =
        unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u16>(), buffer.len() * 2) };
    utf16_text(units.get(start..)?)
}

/// The text of a NUL-terminated UTF-16 buffer.
fn utf16_text(units: &[u16]) -> Option<String> {
    let end = units.iter().position(|&unit| unit == 0)?;
    Some(String::from_utf16_lossy(units.get(..end)?))
}

/// The present Bluetooth serial ports with their direction (FR-PLT-02, Q-163) and, for an
/// outgoing port, the address of the paired device (FR-EXT-19).
#[cfg_attr(not(feature = "bluetooth"), allow(dead_code))]
pub(crate) fn bluetooth_ports() -> Result<Vec<SystemPort>, TransportError> {
    // SAFETY: the GUID is a constant that outlives the call; no enumerator and no window.
    let set = unsafe {
        SetupDiGetClassDevsW(
            &GUID_DEVCLASS_PORTS,
            ptr::null(),
            ptr::null_mut(),
            DIGCF_PRESENT,
        )
    };
    if set == -1 {
        return Err(os_error(last_error()));
    }
    let set = DeviceInfoSet(set);
    let mut ports = Vec::new();
    for index in 0.. {
        let mut device = SP_DEVINFO_DATA {
            cbSize: u32::try_from(size_of::<SP_DEVINFO_DATA>()).unwrap_or(u32::MAX),
            ..SP_DEVINFO_DATA::default()
        };
        // SAFETY: `set` is valid; `device` is initialized with its size as the API requires.
        let found = unsafe { SetupDiEnumDeviceInfo(set.0, index, &raw mut device) };
        if found == 0 {
            let code = last_error();
            if code == ERROR_NO_MORE_ITEMS {
                break;
            }
            return Err(os_error(code));
        }
        let id = instance_id(&set, &device).unwrap_or_default();
        let kind = serial_port_kind(&id);
        if kind != SerialPortKind::Other
            && let Some(name) = port_name(&set, &device)
        {
            ports.push(SystemPort {
                name,
                kind,
                address: bluetooth_address(&id),
            });
        }
    }
    Ok(ports)
}

/// The device instance ID (`BTHENUM\…`); `None` if it cannot be read.
#[cfg_attr(not(feature = "bluetooth"), allow(dead_code))]
fn instance_id(set: &DeviceInfoSet, device: &SP_DEVINFO_DATA) -> Option<String> {
    // MAX_DEVICE_ID_LEN is 200 characters with the NUL.
    let mut buffer = [0u16; 256];
    let len = u32::try_from(buffer.len()).ok()?;
    // SAFETY: `set` and `device` are valid; `buffer` holds `len` writable UTF-16 units.
    let read = unsafe {
        SetupDiGetDeviceInstanceIdW(set.0, device, buffer.as_mut_ptr(), len, ptr::null_mut())
    };
    if read == 0 {
        return None;
    }
    utf16_text(&buffer)
}

/// A registry key, closed when dropped.
struct RegistryKey(HKEY);

impl Drop for RegistryKey {
    fn drop(&mut self) {
        // SAFETY: the key was returned valid by `SetupDiOpenDevRegKey` and is closed only here.
        unsafe { RegCloseKey(self.0) };
    }
}

/// The name of a serial port (`COM3`), the value `PortName` in the hardware key of the device.
#[cfg_attr(not(feature = "bluetooth"), allow(dead_code))]
fn port_name(set: &DeviceInfoSet, device: &SP_DEVINFO_DATA) -> Option<String> {
    // SAFETY: `set` and `device` are valid; the key is opened for reading only.
    let key = unsafe {
        SetupDiOpenDevRegKey(
            set.0,
            device,
            DICS_FLAG_GLOBAL,
            0,
            DIREG_DEV,
            KEY_QUERY_VALUE,
        )
    };
    if key == INVALID_HANDLE_VALUE {
        return None;
    }
    let key = RegistryKey(key);
    let value: Vec<u16> = "PortName".encode_utf16().chain(Some(0)).collect();
    let mut buffer = [0u16; 64];
    let mut size = u32::try_from(size_of_val(&buffer)).ok()?;
    // SAFETY: `key` is open; `value` is NUL-terminated; `buffer` has `size` writable bytes. The
    // function only accepts a string and terminates it with NUL.
    let code = unsafe {
        RegGetValueW(
            key.0,
            ptr::null(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &raw mut size,
        )
    };
    if code != 0 {
        return None;
    }
    utf16_text(&buffer)
}

/// USB printers of the system through `usbprint` (FR-USB-01, FR-PLT-01). Windows has no bus and
/// device numbers: `bus` is 0, `address` numbers the printers from 1.
#[derive(Debug, Default)]
pub struct UsbDiscovery {
    paths: Vec<String>,
}

impl UsbDiscovery {
    /// Creates the discovery; nothing is enumerated until [`DeviceDiscovery::devices`]. The vendor
    /// ID is only needed on other systems.
    pub fn new(_vendor_id: u16) -> Self {
        Self::default()
    }
}

impl DeviceDiscovery for UsbDiscovery {
    fn devices(&mut self) -> Result<Vec<UsbDeviceInfo>, TransportError> {
        self.paths = interface_paths()?;
        Ok(self
            .paths
            .iter()
            .enumerate()
            .filter_map(|(index, path)| {
                let (vendor_id, product_id) = usb_ids(path)?;
                Some(UsbDeviceInfo {
                    vendor_id,
                    product_id,
                    bus: 0,
                    address: u8::try_from(index + 1).ok()?,
                    serial: usb_serial(path),
                    access: None,
                })
            })
            .collect())
    }

    fn open(&mut self, device: &UsbDeviceInfo) -> Result<Box<dyn Transport>, TransportError> {
        let path = usize::from(device.address)
            .checked_sub(1)
            .and_then(|index| self.paths.get(index))
            .filter(|path| usb_ids(path) == Some((device.vendor_id, device.product_id)))
            .ok_or(TransportError::NotFound)?;
        let file = open_file(path, FILE_SHARE_READ | FILE_SHARE_WRITE)?;
        Ok(Box::new(UsbPrint(Device::new(file)?)))
    }
}
