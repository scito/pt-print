// SPDX-License-Identifier: GPL-3.0-only
//! Version from `git describe` (NFR-03); falls back to the package version.
//! On Windows targets also the resources of `pt-print.exe`: version information, icon and
//! application manifest (NFR-PLT-02, ADR 0015).

use std::process::Command;

fn main() {
    let describe = Command::new("git")
        .args(["describe", "--tags", "--always", "--dirty"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty());
    let version = describe.unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned());
    println!("cargo:rustc-env=PT_PRINT_VERSION={version}");
    // `--version -v` (FR-EXT-19): the target and the compiler of this build
    let target = std::env::var("TARGET").unwrap_or_default();
    println!("cargo:rustc-env=PT_PRINT_TARGET={target}");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let rustc = Command::new(rustc)
        .arg("--version")
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map_or_default(|text| text.trim().trim_start_matches("rustc ").to_owned());
    println!("cargo:rustc-env=PT_PRINT_RUSTC={rustc}");
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    println!("cargo:rerun-if-changed=../../.git/refs");
    println!("cargo:rerun-if-changed=../../.git/index");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_resource(&version);
    }
}

const ICON: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../packaging/windows/pt-print.ico"
);
const MANIFEST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../packaging/windows/pt-print.manifest"
);

/// `VERSIONINFO` (Explorer → Properties → Details): the numeric `FILEVERSION`/`PRODUCTVERSION` come
/// from `Cargo.toml` (`major.minor.patch.0`), the text `ProductVersion` from `git describe`.
/// Icon: `packaging/windows/make_icon.py`. Manifest: `asInvoker`, Windows 10/11, UTF-8 code page,
/// long paths.
fn windows_resource(version: &str) {
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed={MANIFEST}");
    let mut resource = winresource::WindowsResource::new();
    resource
        .set("ProductName", "pt-print")
        .set(
            "FileDescription",
            "pt-print – print labels on Brother P-Touch printers",
        )
        .set("FileVersion", env!("CARGO_PKG_VERSION"))
        .set("ProductVersion", version)
        .set("InternalName", "pt-print")
        .set("OriginalFilename", "pt-print.exe")
        .set("LegalCopyright", "The pt-print contributors, GPL-3.0-only")
        .set_icon(ICON)
        .set_manifest_file(MANIFEST);
    if let Err(error) = resource.compile() {
        // Without a resource compiler (rc.exe, windres, llvm-rc) the build stops (ADR 0015).
        println!("cargo::error=Windows resources (version, icon, manifest) not compiled: {error}");
    }
}
