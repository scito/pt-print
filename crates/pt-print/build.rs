// SPDX-License-Identifier: GPL-3.0-only
//! Version from `git describe` (NFR-03) in the repository of `pt-print`; otherwise, e.g. in a source
//! archive, also inside another repository, the package version.
//! On Windows targets also the resources of `pt-print.exe`: version information, icon and
//! application manifest (NFR-PLT-02, ADR 0015).

use std::path::Path;
use std::process::Command;

/// `<hash> <date>` in a source archive, otherwise the placeholder `$Format:…$` (`export-subst` in
/// `.gitattributes`).
const COMMIT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/commit.txt");

fn main() {
    let version = git(&["describe", "--tags", "--always", "--dirty"])
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned());
    println!("cargo:rustc-env=PT_PRINT_VERSION={version}");
    // `--version -v` (FR-EXT-19): the commit, the target and the compiler of this build
    println!("cargo:rustc-env=PT_PRINT_COMMIT={}", commit());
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
    println!("cargo:rerun-if-changed={COMMIT}");
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    println!("cargo:rerun-if-changed=../../.git/refs");
    println!("cargo:rerun-if-changed=../../.git/index");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_resource(&version);
    }
}

/// The trimmed output of `git`; `None` without Git, outside of the repository of `pt-print` or
/// without output.
fn git(args: &[&str]) -> Option<String> {
    is_own_repository().then(|| output_of_git(args)).flatten()
}

/// Whether the repository around the source is that of `pt-print`, not one in which a source
/// archive was unpacked or that was made of it.
fn is_own_repository() -> bool {
    if archive_commit().is_some() {
        return false;
    }
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let top = output_of_git(&["rev-parse", "--show-toplevel"]);
    let top = top.and_then(|top| Path::new(&top).canonicalize().ok());
    top.is_some() && top == workspace.canonicalize().ok()
}

fn output_of_git(args: &[&str]) -> Option<String> {
    Command::new("git")
        .args(args)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

/// `<hash> <date>` in a source archive.
fn archive_commit() -> Option<String> {
    std::fs::read_to_string(COMMIT)
        .ok()
        .filter(|text| !text.starts_with("$Format"))
}

/// `<hash> (<commit date>)` of the source (FR-CLI-05, Q-254): from a source archive, otherwise from
/// Git.
fn commit() -> String {
    archive_commit()
        .or_else(|| git(&["log", "-1", "--no-show-signature", "--format=%H %cs"]))
        .and_then(|text| {
            let (hash, date) = text.trim().split_once(' ')?;
            Some(format!("{hash} ({date})"))
        })
        .unwrap_or_else(|| "unknown".to_owned())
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
