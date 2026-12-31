// SPDX-License-Identifier: GPL-3.0-only
//! Linux packages (FR-INS-05): the RPM spec and the `.deb` metadata stay consistent with the
//! workspace (version, files that exist, the same installed files in every package). The packages
//! themselves are built by `scripts/package-linux.sh` in CI.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Repository files the packages ship, besides the binary.
const SHIPPED: [&str; 14] = [
    "man/pt-print.1",
    "packaging/completions/pt-print.bash",
    "packaging/completions/_pt-print",
    "packaging/completions/pt-print.fish",
    "udev/20-usb-pt-print-permissions.rules",
    "docs/config.example.toml",
    "README.md",
    "CHANGELOG.md",
    "tests/fonts/LICENSE-Roboto.txt",
    "tests/fonts/LICENSE-RobotoMono.txt",
    "tests/fonts/LICENSE-NotoSymbols.txt",
    "tests/fonts/LICENSE-NotoEmoji.txt",
    "LICENSES/Unicode-3.0.txt",
    "tests/fonts/LICENSE-KaTeX.txt",
];

#[test]
fn fr_ins_05_rpm_spec_version_follows_cargo() {
    let spec = read("packaging/rpm/pt-print.spec");
    let version = spec
        .lines()
        .find_map(|line| line.strip_prefix("Version:"))
        .map(str::trim)
        .expect("Version: in the spec");
    assert_eq!(
        version,
        env!("CARGO_PKG_VERSION"),
        "packaging/rpm/pt-print.spec: Version must match Cargo.toml (scripts/release.sh sets both)"
    );
}

/// Source archives (COPR, Homebrew) carry the commit for `--version -v` (FR-CLI-05, Q-254).
#[test]
fn fr_cli_05_source_archives_carry_the_commit() {
    assert!(
        read(".gitattributes")
            .lines()
            .any(|line| line == "crates/pt-print/commit.txt export-subst")
    );
    // the placeholder in the repository, `<hash> <date>` in a source archive
    let commit = read("crates/pt-print/commit.txt");
    assert!(
        commit == "$Format:%H %cs$\n" || commit.trim().split(' ').count() == 2,
        "{commit}"
    );
}

#[test]
fn fr_ins_05_rpm_spec_ships_binary_man_page_udev_rule_and_docs() {
    let spec = read("packaging/rpm/pt-print.spec");
    for file in SHIPPED.iter().chain(&["LICENSE"]) {
        assert!(spec.contains(file), "the RPM spec does not ship {file}");
    }
    for installed in [
        "%{_bindir}/pt-print",
        "%{_mandir}/man1/pt-print.1",
        "%{_udevrulesdir}/20-usb-pt-print-permissions.rules",
        "%{bash_completions_dir}/pt-print\n",
        "%{zsh_completions_dir}/_pt-print\n",
        "%{fish_completions_dir}/pt-print.fish\n",
        "%udev_rules_update",
    ] {
        assert!(spec.contains(installed), "the RPM spec misses {installed}");
    }
}

/// The asset sources of `[package.metadata.deb]`, relative to the repository root.
fn deb_assets() -> Vec<(String, String)> {
    let manifest = read("crates/pt-print/Cargo.toml");
    let section = manifest
        .split("[package.metadata.deb]")
        .nth(1)
        .expect("[package.metadata.deb] in crates/pt-print/Cargo.toml");
    section
        .lines()
        .map(str::trim)
        .take_while(|line| !line.starts_with("[["))
        .filter_map(|line| line.strip_prefix("[\""))
        .map(|line| {
            let mut fields = line.split('"');
            let source = fields.next().unwrap().replace("../../", "");
            let target = fields.nth(1).unwrap().to_owned();
            (source, target)
        })
        .collect()
}

#[test]
fn fr_ins_05_deb_assets_exist_and_match_the_rpm() {
    let assets = deb_assets();
    let sources: Vec<&str> = assets.iter().map(|(source, _)| source.as_str()).collect();
    for file in SHIPPED {
        assert!(sources.contains(&file), "the .deb does not ship {file}");
        assert!(root().join(file).is_file(), "{file} does not exist");
    }
    for (source, target) in [
        ("target/release/pt-print", "usr/bin/"),
        ("man/pt-print.1", "usr/share/man/man1/"),
        (
            "udev/20-usb-pt-print-permissions.rules",
            "usr/lib/udev/rules.d/",
        ),
        (
            "packaging/completions/pt-print.bash",
            "usr/share/bash-completion/completions/pt-print",
        ),
        (
            "packaging/completions/_pt-print",
            "usr/share/zsh/vendor-completions/",
        ),
        (
            "packaging/completions/pt-print.fish",
            "usr/share/fish/vendor_completions.d/",
        ),
    ] {
        assert!(
            assets.contains(&(source.to_owned(), target.to_owned())),
            "the .deb must install {source} to /{target}"
        );
    }
}

#[test]
fn fr_ins_05_deb_maintainer_scripts_reload_udev() {
    let manifest = read("crates/pt-print/Cargo.toml");
    assert!(manifest.contains("maintainer-scripts = \"../../packaging/debian/\""));
    for script in ["postinst", "postrm"] {
        let text = read(&format!("packaging/debian/{script}"));
        assert!(text.starts_with("#!/bin/sh"), "{script}: shebang");
        assert!(text.contains("udevadm control --reload-rules"), "{script}");
    }
}

#[test]
fn fr_ins_05_tarball_ships_the_same_files() {
    let script = read("scripts/package-linux.sh");
    for file in SHIPPED.iter().chain(&["LICENSE"]) {
        assert!(script.contains(file), "the tarball does not ship {file}");
    }
}

/// Publishing a release starts the COPR build from its source RPM (FR-INS-05, Q-165).
#[test]
fn fr_ins_05_copr_build_when_a_release_is_published() {
    let workflow = read(".github/workflows/copr.yml");
    for part in [
        "types: [published]",
        "workflow_dispatch:",
        "secrets.COPR_CONFIG",
        "scit0/pt-print srpm/*.src.rpm",
        // new Fedora versions (Q-166)
        "schedule:",
        "scripts/copr-chroots.sh --add",
    ] {
        assert!(workflow.contains(part), "copr.yml misses {part}");
    }
    assert!(read("README.md").contains("gh secret set COPR_CONFIG"));
    // the oldest version copr-chroots.sh adds
    assert!(read("scripts/deps.sh").contains("\nFEDORA_RELEASE="));
}

/// Both Homebrew formulas (FR-PLT-06, Q-162) point to the same release and have the lines that
/// scripts/homebrew-formula.sh replaces; publishing a release runs the script.
#[test]
fn fr_plt_06_homebrew_formulas_are_set_when_a_release_is_published() {
    let value = |formula: &str, key: &str| {
        let start = format!("  {key} \"");
        let text = read(&format!("HomebrewFormula/{formula}.rb"));
        let line = text.lines().find_map(|l| l.strip_prefix(&start));
        line.and_then(|l| l.strip_suffix('"')).unwrap().to_owned()
    };
    let version = value("pt-print", "version");
    let repository = "https://github.com/scito/pt-print";
    assert_eq!(
        value("pt-print", "url"),
        format!("{repository}/releases/download/v{version}/pt-print-v{version}-macos-arm64.tar.gz")
    );
    assert_eq!(
        value("pt-print-source", "url"),
        format!("{repository}/archive/refs/tags/v{version}.tar.gz")
    );
    for (formula, other) in [
        ("pt-print", "pt-print-source"),
        ("pt-print-source", "pt-print"),
    ] {
        let sha256 = value(formula, "sha256");
        assert!(sha256.len() == 64 && sha256.chars().all(|c| c.is_ascii_hexdigit()));
        let text = read(&format!("HomebrewFormula/{formula}.rb"));
        for shell in ["bash", "zsh", "fish"] {
            let install = format!("{shell}_completion.install");
            assert!(text.contains(&install), "{formula}: {install} (FR-EXT-12)");
        }
        let conflict = format!("conflicts_with \"scito/pt-print/{other}\"");
        assert!(text.contains(&conflict), "{formula}: {conflict}");
    }
    let workflow = read(".github/workflows/homebrew.yml");
    assert!(workflow.contains("types: [published]"));
    assert!(workflow.contains("scripts/homebrew-formula.sh"));
    // the files of a draft release are not public
    assert!(!read(".github/workflows/release.yml").contains("homebrew-formula.sh"));
}

#[test]
fn fr_plt_06_release_notes_are_generated_by_the_release_workflow() {
    assert!(read(".github/workflows/release.yml").contains("scripts/release-notes.sh"));
    let script = read("scripts/release-notes.sh");
    for part in [
        "## Changes",
        "### Merged pull requests",
        "**Commit log**",
        "## Installation",
    ] {
        assert!(script.contains(part), "the release notes miss {part}");
    }
    // the supported systems are the ones of the README
    let readme = read("README.md");
    for system in ["Fedora 45", "glibc 2.39 or newer", "macOS 27.2 or newer"] {
        assert!(script.contains(system), "the release notes miss {system}");
        assert!(readme.contains(system), "README.md misses {system}");
    }
}

/// `pt-print.exe` starts without the Visual C++ Redistributable (NFR-15, FR-PLT-06, ADR 0020): the
/// C runtime is linked statically and both workflows check the DLL imports.
#[test]
fn nfr_15_windows_c_runtime_is_linked_statically() {
    let config = read(".cargo/config.toml");
    assert!(config.contains(r#"[target.'cfg(all(windows, target_env = "msvc"))']"#));
    assert!(config.contains("target-feature=+crt-static"));
    for (workflow, exe) in [
        ("ci.yml", "target/release/pt-print.exe"),
        (
            "release.yml",
            "target/${{ matrix.target }}/release/pt-print.exe",
        ),
    ] {
        let text = read(&format!(".github/workflows/{workflow}"));
        let check = format!("scripts/check-runtime-deps.sh {exe}");
        assert!(text.contains(&check), "{workflow}: {check}");
    }
    // RUSTFLAGS would replace the flags of .cargo/config.toml
    assert!(!read(".github/workflows/release.yml").contains("RUSTFLAGS"));
    assert!(read(".github/workflows/ci.yml").contains("unset RUSTFLAGS"));
}

/// The repository is its own Homebrew tap (FR-PLT-06, Q-160): the documented commands.
#[test]
fn fr_plt_06_repository_is_a_homebrew_tap() {
    for command in [
        "brew tap scito/pt-print https://github.com/scito/pt-print",
        "brew install scito/pt-print/pt-print\n",
        "brew install scito/pt-print/pt-print-source\n",
    ] {
        assert!(read("README.md").contains(command), "{command}");
    }
    let notes = read("scripts/release-notes.sh");
    assert!(notes.contains("brew install scito/pt-print/pt-print\\`"));
    assert!(notes.contains("pt-print-source"));
    // both formulas are installed when they change, after a release and every week (Q-203)
    let workflow = read(".github/workflows/homebrew-tap.yml");
    for part in [
        "brew tap scito/pt-print",
        "brew install scito/pt-print/pt-print\n",
        "brew install scito/pt-print/pt-print-source\n",
        "- \"HomebrewFormula/**\"",
        "workflows: [Homebrew]",
        "- cron:",
    ] {
        assert!(workflow.contains(part), "homebrew-tap.yml misses {part}");
    }
    assert!(read(".github/workflows/homebrew.yml").contains("\nname: Homebrew\n"));
    assert!(!read(".github/workflows/macos.yml").contains("brew tap"));
}

/// The macOS tarball (FR-PLT-06, Q-161) is built, checked (NFR-15) and attached to the release.
#[test]
fn fr_plt_06_macos_tarball_is_part_of_the_release() {
    let script = read("scripts/package-macos.sh");
    for file in SHIPPED
        .iter()
        .chain(&["LICENSE", "tests/fonts/LICENSE-KaTeX.txt"])
    {
        // the man page of the platform, no udev on macOS
        let file = file.replace("man/pt-print.1", "man/macos/pt-print.1");
        if !file.starts_with("udev/") {
            assert!(script.contains(&file), "the macOS tarball misses {file}");
            assert!(root().join(&file).exists(), "{file}");
        }
    }
    for workflow in ["macos.yml", "release.yml"] {
        let text = read(&format!(".github/workflows/{workflow}"));
        assert!(text.contains("scripts/package-macos.sh"), "{workflow}");
    }
    let release = read(".github/workflows/release.yml");
    assert!(release.contains("needs: [windows, linux, macos, srpm, sbom]"));
    assert!(release.contains("macos:arm64:aarch64-apple-darwin"));
    for file in ["README.md", "scripts/release-notes.sh"] {
        assert!(read(file).contains("-macos-arm64.tar.gz"), "{file}");
    }
}
