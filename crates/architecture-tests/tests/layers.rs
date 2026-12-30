// SPDX-License-Identifier: GPL-3.0-only
//! NFR-12: only allowed edges between project crates; selected external crates only in their
//! layer. Reads the declared dependencies of every workspace member from `cargo metadata`.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;
use std::process::Command;

use serde_json::Value;

/// Allowed normal/build dependencies between project crates (NFR-12).
const ALLOWED_EDGES: &[(&str, &[&str])] = &[
    ("pt-print", &["pt-print-core"]),
    ("pt-print-core", &["pt-print-render", "pt-print-protocol"]),
    ("pt-print-render", &[]),
    ("pt-print-protocol", &["pt-print-transport"]),
    ("pt-print-transport", &[]),
    ("architecture-tests", &[]),
];

/// Layer order from top to bottom; dev-dependencies may only point downwards (test doubles).
const LAYERS: &[&str] = &[
    "pt-print",
    "pt-print-core",
    "pt-print-render",
    "pt-print-protocol",
    "pt-print-transport",
];

/// External crates and the only project crates allowed to depend on them (NFR-12).
const RESTRICTED: &[(&str, &[&str])] = &[
    ("clap", &["pt-print"]),
    ("clap_mangen", &["pt-print"]),
    ("clap_complete", &["pt-print"]),
    // Config directory, image viewer: effects of the CLI (FR-CFG-01, FR-PRV-01).
    ("etcetera", &["pt-print"]),
    ("opener", &["pt-print"]),
    // VERSIONINFO of pt-print.exe, build dependency (NFR-PLT-02, ADR 0015).
    ("winresource", &["pt-print"]),
    // Parsing the configuration and `--lp-options` are rules of the core (FR-CFG, FR-LP-02);
    // the CLI tests split README examples with it.
    ("toml", &["pt-print-core"]),
    ("shlex", &["pt-print-core", "pt-print"]),
    ("nusb", &["pt-print-transport"]),
    ("bluer", &["pt-print-transport"]),
    ("tokio", &["pt-print-transport"]),
    // Windows and macOS transports (FR-PLT-01, FR-PLT-02, ADR 0012).
    ("serialport", &["pt-print-transport"]),
    ("windows-sys", &["pt-print-transport"]),
    ("swash", &["pt-print-render"]),
    ("unicode-bidi", &["pt-print-render"]),
    ("skrifa", &["pt-print-render"]),
    ("fontique", &["pt-print-render"]),
    // Embedded fonts, also a build dependency (FR-PLT-03, ADR 0021).
    ("flate2", &["pt-print-render"]),
    // QR codes (FR-QR-01, ADR 0013); the decoder only in tests.
    ("qrcode", &["pt-print-render"]),
    ("rqrr", &["pt-print-render"]),
    // LaTeX formulas (FR-TEX-04, ADR 0019).
    ("ratex-katex-fonts", &["pt-print-render"]),
    ("ratex-layout", &["pt-print-render"]),
    ("ratex-parser", &["pt-print-render"]),
    ("ratex-types", &["pt-print-render"]),
    ("image", &["pt-print-render", "pt-print-core"]),
];

/// Declared dependency of a workspace member: (name, kind) with kind "normal", "dev" or "build".
type Dependencies = BTreeMap<String, Vec<(String, String)>>;

fn workspace_dependencies() -> Dependencies {
    let output = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: Value = serde_json::from_slice(&output.stdout).expect("valid JSON");
    metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .map(|package| {
            let name = package["name"].as_str().expect("name").to_owned();
            let deps = package["dependencies"]
                .as_array()
                .expect("dependencies")
                .iter()
                .map(|dep| {
                    let kind = dep["kind"].as_str().unwrap_or("normal").to_owned();
                    (dep["name"].as_str().expect("dep name").to_owned(), kind)
                })
                .collect();
            (name, deps)
        })
        .collect()
}

fn layer(name: &str) -> Option<usize> {
    LAYERS.iter().position(|layer| *layer == name)
}

/// Dev-dependencies may point to any lower layer (test doubles behind feature `testing`), but
/// never upwards and never between render and protocol, which do not know each other.
fn is_lower_layer_test_double(member: &str, dep: &str) -> bool {
    let sideways =
        [member, dep].contains(&"pt-print-render") && [member, dep].contains(&"pt-print-protocol");
    matches!((layer(member), layer(dep)), (Some(from), Some(to)) if to > from) && !sideways
}

#[test]
fn nfr_12_dev_dependency_rule() {
    assert!(is_lower_layer_test_double("pt-print", "pt-print-transport"));
    assert!(is_lower_layer_test_double(
        "pt-print-core",
        "pt-print-protocol"
    ));
    assert!(!is_lower_layer_test_double(
        "pt-print-transport",
        "pt-print-protocol"
    ));
    assert!(!is_lower_layer_test_double(
        "pt-print-render",
        "pt-print-protocol"
    ));
}

#[test]
fn nfr_12_every_member_is_known() {
    for member in workspace_dependencies().keys() {
        assert!(
            ALLOWED_EDGES.iter().any(|(name, _)| name == member),
            "workspace member {member} has no rule in ALLOWED_EDGES"
        );
    }
}

#[test]
fn nfr_12_project_crates_only_use_allowed_edges() {
    let deps = workspace_dependencies();
    let project: Vec<&String> = deps.keys().collect();
    let mut violations = Vec::new();
    for (member, member_deps) in &deps {
        let allowed = ALLOWED_EDGES
            .iter()
            .find(|(name, _)| name == member)
            .map_or(&[][..], |(_, allowed)| *allowed);
        for (dep, kind) in member_deps.iter().filter(|(dep, _)| project.contains(&dep)) {
            let ok = allowed.contains(&dep.as_str())
                || (kind == "dev" && is_lower_layer_test_double(member, dep));
            if !ok {
                violations.push(format!("{member} -> {dep} ({kind})"));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "forbidden dependencies: {violations:?}"
    );
}

#[test]
fn nfr_12_restricted_external_crates() {
    let mut violations = Vec::new();
    for (member, member_deps) in workspace_dependencies() {
        for (dep, kind) in member_deps {
            if let Some((_, allowed)) = RESTRICTED.iter().find(|(name, _)| *name == dep)
                && !allowed.contains(&member.as_str())
            {
                violations.push(format!("{member} -> {dep} ({kind})"));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "restricted crates used outside their layer: {violations:?}"
    );
}

/// The one file allowed to contain `unsafe` (NFR-05, Q-31, ADR 0012).
const UNSAFE_FILE: &str = "crates/pt-print-transport/src/windows.rs";

fn rust_files(dir: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "target") {
                rust_files(&path, files);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
}

#[test]
fn nfr_05_unsafe_only_in_the_windows_module() {
    let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let mut files = Vec::new();
    rust_files(&root.join("crates"), &mut files);
    let mut found = Vec::new();
    for file in &files {
        let relative = file
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(file).unwrap();
        let mentions = text.lines().any(|line| {
            let code = line.split("//").next().unwrap_or_default();
            code.contains("unsafe ") || code.contains("unsafe_code") || code.contains("unsafe{")
        });
        // this test names `unsafe` in strings
        if mentions
            && relative != UNSAFE_FILE
            && !relative.starts_with("crates/architecture-tests/")
        {
            found.push(relative);
        }
    }
    assert!(found.is_empty(), "unsafe outside {UNSAFE_FILE}: {found:?}");
    let windows = std::fs::read_to_string(root.join(UNSAFE_FILE)).unwrap();
    assert!(windows.contains("#![allow(unsafe_code)]"));
    // every unsafe block is explained
    let lines: Vec<&str> = windows.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        if line.contains("unsafe {") {
            let before = lines[..index]
                .iter()
                .rev()
                .take(4)
                .any(|l| l.contains("// SAFETY:"));
            assert!(
                before,
                "{UNSAFE_FILE}:{}: unsafe without // SAFETY:",
                index + 1
            );
        }
    }
}

/// The only file that knows the library for formulas (FR-TEX-04).
const FORMULA_ADAPTER: &str = "crates/pt-print-render/src/math/ratex.rs";

/// FR-TEX-04: so that the library can be changed, no other file uses its crates.
#[test]
fn fr_tex_04_one_file_uses_the_formula_library() {
    let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let mut files = Vec::new();
    rust_files(&root.join("crates"), &mut files);
    let found: Vec<String> = files
        .iter()
        .filter(|file| std::fs::read_to_string(file).unwrap().contains("ratex_"))
        .map(|file| {
            file.strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .filter(|file| !file.starts_with("crates/architecture-tests/"))
        .collect();
    assert_eq!(found, [FORMULA_ADAPTER]);
}
