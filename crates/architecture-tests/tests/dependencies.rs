// SPDX-License-Identifier: GPL-3.0-only
//! NFR-11: the table "In use" of `docs/dependencies.md` lists exactly the direct dependencies of
//! the workspace (normal, build and dev) with a version compatible to `Cargo.lock`.
//!
//! - A new or removed dependency, or a new major version (`0.x`: new minor version), fails until
//!   the row is written or changed by hand: that is the reminder for the review per NFR-11.
//! - Compatible updates (Dependabot, `cargo update`) pass; `UPDATE_GOLDEN=1 cargo test -p
//!   architecture-tests --test dependencies` writes their exact versions into the table.
//!
//! Reads `Cargo.lock` itself instead of `cargo metadata`: works offline and also sees the
//! dependencies of other platforms, whose crates are not downloaded.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

const DOC: &str = "docs/dependencies.md";
const TABLE_HEADING: &str = "## In use";

/// One `[[package]]` of `Cargo.lock`: name, version and dependency entries
/// (`"name"` or `"name version"` if several versions are locked).
struct LockedPackage {
    name: String,
    version: String,
    dependencies: Vec<String>,
}

fn unquote(text: &str) -> String {
    text.trim()
        .trim_end_matches(',')
        .trim()
        .trim_matches('"')
        .to_owned()
}

fn locked_packages(lock: &str) -> Vec<LockedPackage> {
    let mut packages = Vec::new();
    for block in lock.split("[[package]]").skip(1) {
        let mut package = LockedPackage {
            name: String::new(),
            version: String::new(),
            dependencies: Vec::new(),
        };
        let mut in_dependencies = false;
        for line in block.lines() {
            let line = line.trim();
            if in_dependencies {
                if line.starts_with(']') {
                    in_dependencies = false;
                } else if !line.is_empty() {
                    package.dependencies.push(unquote(line));
                }
            } else if let Some(value) = line.strip_prefix("name = ") {
                package.name = unquote(value);
            } else if let Some(value) = line.strip_prefix("version = ") {
                package.version = unquote(value);
            } else if line.starts_with("dependencies = [") {
                in_dependencies = !line.ends_with(']');
            }
        }
        packages.push(package);
    }
    packages
}

/// Direct dependencies of the workspace members: crate name → locked versions.
fn direct_dependencies() -> BTreeMap<String, BTreeSet<String>> {
    let lock = std::fs::read_to_string(root().join("Cargo.lock")).unwrap();
    let packages = locked_packages(&lock);
    let members: BTreeSet<&str> = std::fs::read_dir(root().join("crates"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter_map(|dir| {
            packages
                .iter()
                .find(|package| package.name == dir)
                .map(|package| package.name.as_str())
        })
        .collect();
    assert!(members.contains("pt-print"), "workspace members not found");
    let mut direct: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for package in packages
        .iter()
        .filter(|p| members.contains(p.name.as_str()))
    {
        for entry in &package.dependencies {
            let (name, version) = if let Some((name, version)) = entry.split_once(' ') {
                (name, version.to_owned())
            } else {
                let mut versions = packages.iter().filter(|p| p.name == *entry);
                let locked = versions.next().expect("locked package");
                assert!(versions.next().is_none(), "{entry}: version missing");
                (entry.as_str(), locked.version.clone())
            };
            if !members.contains(name) {
                // without SemVer build metadata (`toml` 1.2.3+spec-1.1.0)
                let version = version.split('+').next().unwrap_or_default().to_owned();
                direct.entry(name.to_owned()).or_default().insert(version);
            }
        }
    }
    direct
}

/// Row of the table: line index, crate name, documented version.
fn table_rows(doc: &str) -> Vec<(usize, String, String)> {
    let lines: Vec<&str> = doc.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.starts_with(TABLE_HEADING))
        .unwrap_or_else(|| panic!("{DOC}: heading '{TABLE_HEADING}' missing"));
    lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .skip_while(|(_, line)| !line.starts_with('|'))
        .take_while(|(_, line)| line.starts_with('|'))
        .skip(2) // header and separator
        .map(|(index, line)| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            (
                index,
                cells[1].trim_matches('`').to_owned(),
                cells[2].to_owned(),
            )
        })
        .collect()
}

/// Same major version, for `0.x` the same minor version (Cargo's compatibility rule).
fn compatible(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> {
        v.split(['.', '-', '+'])
            .take(3)
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    };
    let (a, b) = (parts(a), parts(b));
    // the parts up to the first non-zero one (at most major.minor.patch) must be equal
    let significant = a.iter().position(|part| *part != 0).unwrap_or(2).min(2);
    a.len() == 3 && b.len() == 3 && a[..=significant] == b[..=significant]
}

#[test]
fn nfr_11_compatibility_rule() {
    assert!(compatible("4.6.10", "4.7.0"));
    assert!(!compatible("4.6.10", "5.0.0"));
    assert!(compatible("0.25.10", "0.25.11"));
    assert!(!compatible("0.61.2", "0.101.0"));
    assert!(!compatible("0.0.1", "0.0.2"));
}

#[test]
fn nfr_11_dependencies_documented() {
    let path = root().join(DOC);
    let doc = std::fs::read_to_string(&path).unwrap();
    let direct = direct_dependencies();
    let rows = table_rows(&doc);
    let mut lines: Vec<String> = doc.lines().map(str::to_owned).collect();
    let mut problems = Vec::new();

    for (index, name, documented) in &rows {
        let Some(locked) = direct.get(name) else {
            problems.push(format!(
                "`{name}` is no longer a direct dependency: remove the row"
            ));
            continue;
        };
        if locked.contains(documented) {
            continue;
        }
        match locked.iter().find(|version| compatible(documented, version)) {
            Some(version) if std::env::var_os("UPDATE_GOLDEN").is_some() => {
                lines[*index] = lines[*index].replacen(
                    &format!("| {documented} |"),
                    &format!("| {version} |"),
                    1,
                );
            }
            Some(version) => problems.push(format!(
                "`{name}`: documented {documented}, locked {version}: run UPDATE_GOLDEN=1 cargo test \
                 -p architecture-tests --test dependencies"
            )),
            None => problems.push(format!(
                "`{name}`: documented {documented}, locked {}: new major version, review per \
                 NFR-11 and update the row by hand",
                locked.iter().cloned().collect::<Vec<_>>().join(", ")
            )),
        }
    }
    let documented: BTreeSet<&str> = rows.iter().map(|(_, name, _)| name.as_str()).collect();
    for (name, versions) in &direct {
        if !documented.contains(name.as_str()) {
            problems.push(format!(
                "`{name}` {} has no row: review per NFR-11 and add it",
                versions.iter().cloned().collect::<Vec<_>>().join(", ")
            ));
        }
    }

    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        let mut text = lines.join("\n");
        if doc.ends_with('\n') {
            text.push('\n');
        }
        if text != doc {
            std::fs::write(&path, text).unwrap();
        }
    }
    assert!(
        problems.is_empty(),
        "{DOC}, table '{TABLE_HEADING}':\n- {}",
        problems.join("\n- ")
    );
}
