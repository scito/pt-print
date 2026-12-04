//! NFA-12: only allowed edges between project crates; selected external crates only in their
//! layer. Reads the declared dependencies of every workspace member from `cargo metadata`.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;
use std::process::Command;

use serde_json::Value;

/// Allowed normal/build dependencies between project crates (NFA-12).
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

/// External crates and the only project crates allowed to depend on them (NFA-12).
const RESTRICTED: &[(&str, &[&str])] = &[
    ("clap", &["pt-print"]),
    ("clap_mangen", &["pt-print"]),
    // Config directory, image viewer: effects of the CLI (FA-CFG-01, FA-PRV-01).
    ("etcetera", &["pt-print"]),
    ("opener", &["pt-print"]),
    // Parsing the configuration and `--lp-options` are rules of the core (FA-CFG, FA-LP-02);
    // the CLI tests split README examples with it.
    ("toml", &["pt-print-core"]),
    ("shlex", &["pt-print-core", "pt-print"]),
    ("nusb", &["pt-print-transport"]),
    ("bluer", &["pt-print-transport"]),
    ("tokio", &["pt-print-transport"]),
    ("swash", &["pt-print-render"]),
    ("fontique", &["pt-print-render"]),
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
fn nfa_12_dev_dependency_rule() {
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
fn nfa_12_every_member_is_known() {
    for member in workspace_dependencies().keys() {
        assert!(
            ALLOWED_EDGES.iter().any(|(name, _)| name == member),
            "workspace member {member} has no rule in ALLOWED_EDGES"
        );
    }
}

#[test]
fn nfa_12_project_crates_only_use_allowed_edges() {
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
fn nfa_12_restricted_external_crates() {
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
