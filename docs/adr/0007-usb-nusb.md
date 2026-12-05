# 0007 USB with `nusb`

- Status: accepted
- Date: 2026-12-04
- Requirements: FR-USB-01, NFR-11, NFR-15, Q-46

## Context

USB access needs enumeration, detaching the kernel driver (`usblp`), claiming interface 0 and bulk transfers on endpoints `0x02`/`0x81`.

## Options

1. `rusb` (libusb binding): no release since 2024-04, links `libusb`.
2. `nusb`: pure Rust, talks to usbfs directly, maintained.

## Decision

`nusb`, only in `pt-print-transport`, behind the `Transport`/`DeviceDiscovery` traits. `rusb` is banned in `deny.toml`.

## Consequences

No `libusb` at runtime (NFR-15). Packet size: writes of up to 128 bytes as in C; the USB stack splits them into 64-byte packets (E21).
