// SPDX-License-Identifier: GPL-3.0-only
//! The paired devices from the program `bluetoothctl` of BlueZ (FR-EXT-14, ADR 0024; Linux only).

use std::io::{self, Read as _};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use crate::{PairedDevice, PairedState, TransportError};

const PROGRAM: &str = "bluetoothctl";

/// The devices paired with this computer. Without the BlueZ service `bluetoothctl` waits without
/// end, so it is stopped after `limit` (Q-230 (6)).
pub(crate) fn paired_devices(limit: Duration) -> Result<Vec<PairedDevice>, TransportError> {
    let mut command = Command::new(PROGRAM);
    command.args(["devices", "Paired"]);
    query(command, limit)
}

/// The state of the paired device `address` from `bluetoothctl info` (FR-EXT-19); does not
/// connect to it and gives up after `limit`.
pub(crate) fn device_state(address: &str, limit: Duration) -> Result<PairedState, TransportError> {
    let mut command = Command::new(PROGRAM);
    command.args(["info", address]);
    query_state(command, limit)
}

/// Runs `command` for at most `limit` and reads the state of a device from its output.
fn query_state(command: Command, limit: Duration) -> Result<PairedState, TransportError> {
    let (status, output, errors) = run(command, limit)?;
    match state(&output) {
        Some(state) if status.success() => Ok(state),
        _ => Err(failure(status, &output, &errors)),
    }
}

/// `Connected: yes`, `Trusted: yes` and the UUID of the Serial Port Profile (`00001101-…`) of
/// `bluetoothctl info`; `None` without a line `Paired:`, e.g. for an unknown address
/// (`Device <MAC> not available`).
fn state(output: &str) -> Option<PairedState> {
    output
        .lines()
        .any(|line| line.trim().starts_with("Paired:"))
        .then(|| {
            let yes = |key: &str| {
                output
                    .lines()
                    .filter_map(|line| line.trim().strip_prefix(key))
                    .any(|value| value.trim() == "yes")
            };
            PairedState {
                connected: yes("Connected:"),
                trusted: yes("Trusted:"),
                serial_port: output.lines().any(|line| {
                    line.trim().starts_with("UUID:")
                        && line.contains("(00001101-0000-1000-8000-00805f9b34fb)")
                }),
            }
        })
}

/// Runs `command` for at most `limit` and reads the devices from its output.
fn query(command: Command, limit: Duration) -> Result<Vec<PairedDevice>, TransportError> {
    let (status, output, errors) = run(command, limit)?;
    let devices: Vec<PairedDevice> = output.lines().filter_map(device).collect();
    if status.success() && (!devices.is_empty() || output.trim().is_empty()) {
        return Ok(devices);
    }
    Err(failure(status, &output, &errors))
}

/// The reason of a failed `bluetoothctl`: its last line, e.g. `No default controller available`.
fn failure(status: std::process::ExitStatus, output: &str, errors: &str) -> TransportError {
    let reason = [errors, output]
        .iter()
        .find_map(|text| text.lines().map(str::trim).rfind(|line| !line.is_empty()))
        .map_or_else(|| format!("{PROGRAM} failed: {status}"), printable);
    TransportError::Io(reason)
}

/// Runs `command` for at most `limit`: its exit status, output and errors.
fn run(
    mut command: Command,
    limit: Duration,
) -> Result<(std::process::ExitStatus, String, String), TransportError> {
    let failed = |error: io::Error| TransportError::Io(error.to_string());
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => TransportError::Io(format!("{PROGRAM} command not found")),
            _ => failed(error),
        })?;
    let (sender, receiver) = mpsc::channel();
    let pipes = (child.stdout.take(), child.stderr.take());
    std::thread::spawn(move || {
        let (mut output, mut errors) = (Vec::new(), Vec::new());
        // What cannot be read is missing in the text, the exit code still counts.
        if let (Some(mut stdout), Some(mut stderr)) = pipes {
            let _ = stdout.read_to_end(&mut output);
            let _ = stderr.read_to_end(&mut errors);
        }
        let _ = sender.send((output, errors));
    });
    let Ok((output, errors)) = receiver.recv_timeout(limit) else {
        // It may have ended by itself in the meantime.
        let _ = child.kill();
        let _ = child.wait();
        return Err(TransportError::Io(
            "no answer from the Bluetooth service".to_owned(),
        ));
    };
    let status = child.wait().map_err(failed)?;
    Ok((
        status,
        String::from_utf8_lossy(&output).into_owned(),
        String::from_utf8_lossy(&errors).into_owned(),
    ))
}

/// `Device <MAC> <name>`; other lines are no devices.
fn device(line: &str) -> Option<PairedDevice> {
    let (address, name) = line.trim().strip_prefix("Device ")?.split_once(' ')?;
    Some(PairedDevice {
        address: address.to_owned(),
        name: printable(name),
    })
}

/// Without control characters: the other device chooses its name.
fn printable(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str) -> Result<Vec<PairedDevice>, TransportError> {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        query(command, Duration::from_secs(10))
    }

    fn reason(result: Result<Vec<PairedDevice>, TransportError>) -> String {
        result.unwrap_err().to_string()
    }

    #[test]
    fn fr_ext_14_devices() {
        let devices = shell(
            "echo 'Device EC:79:49:00:11:22 PT-P710BT1234'; echo '[CHG] something else'; \
             printf 'Device 00:11:22:33:44:55 My \\033[31mphone \\n'",
        )
        .unwrap();
        let device = |address: &str, name: &str| PairedDevice {
            address: address.into(),
            name: name.into(),
        };
        assert_eq!(
            devices,
            [
                device("EC:79:49:00:11:22", "PT-P710BT1234"),
                device("00:11:22:33:44:55", "My [31mphone"),
            ]
        );
        assert_eq!(shell("true"), Ok(Vec::new()));
    }

    /// FR-EXT-19: the state of `bluetoothctl info` (output of BlueZ 5.88, shortened).
    #[test]
    fn fr_ext_19_state() {
        let state = |script: &str| {
            let mut command = Command::new("sh");
            command.args(["-c", script]);
            query_state(command, Duration::from_secs(10))
        };
        let info = "printf 'Device B4:22:00:EB:CF:83 (public)\\n\\tPaired: yes\\n\\t\
                    Trusted: yes\\n\\tConnected: no\\n\\tUUID: Serial Port               \
                    (00001101-0000-1000-8000-00805f9b34fb)\\nDBG: cs_proxies is empty\\n\\t\
                    BREDR.Connected: no\\n'";
        assert_eq!(
            state(info),
            Ok(PairedState {
                connected: false,
                trusted: true,
                serial_port: true,
            })
        );
        assert_eq!(
            state(
                "printf 'Device 00:11:22:33:44:55 (public)\\n\\tPaired: yes\\n\\tConnected: yes\\n'"
            ),
            Ok(PairedState {
                connected: true,
                trusted: false,
                serial_port: false,
            })
        );
        assert_eq!(
            reason_of(state("echo 'Device 00:00:00:00:00:01 not available'")),
            "Device 00:00:00:00:00:01 not available"
        );
    }

    fn reason_of(result: Result<PairedState, TransportError>) -> String {
        result.unwrap_err().to_string()
    }

    #[test]
    fn fr_ext_14_failures() {
        assert_eq!(
            reason(shell(
                "echo out; echo first >&2; echo 'no D-Bus' >&2; exit 1"
            )),
            "no D-Bus"
        );
        for code in [0, 1] {
            let script = format!("echo 'No default controller available'; exit {code}");
            assert_eq!(reason(shell(&script)), "No default controller available");
        }
        assert_eq!(
            reason(shell("exit 3")),
            "bluetoothctl failed: exit status: 3"
        );
        assert_eq!(
            reason(query(
                Command::new("/no/such/bluetoothctl"),
                Duration::from_secs(2)
            )),
            "bluetoothctl command not found"
        );
    }

    #[test]
    fn fr_ext_14_no_answer() {
        let mut command = Command::new("sh");
        command.args([
            "-c",
            "echo 'Waiting to connect to bluetoothd...'; exec sleep 60",
        ]);
        let start = std::time::Instant::now();
        assert_eq!(
            reason(query(command, Duration::from_millis(100))),
            "no answer from the Bluetooth service"
        );
        assert!(start.elapsed() < Duration::from_secs(30));
    }
}
