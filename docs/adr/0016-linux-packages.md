# 0016 Linux packages: tarball, `.deb` with `cargo-deb`, RPM in COPR from a source RPM

- Status: accepted
- Date: 2026-12-06
- Requirements: FR-INS-05, FR-INS-01, FR-INS-02, FR-INS-04, NFR-03, NFR-15

## Context

Q-125: `pt-print` is distributed on Linux as a tarball, an RPM in a COPR repository and a `.deb`, each for x86_64 and aarch64. Every package installs the binary, the man page and the udev rule (FR-INS-02). COPR accepts only source packages and builds them without network access by default; Debian packages need a control file and maintainer scripts.

## Options

1. RPM: (a) a spec file built by COPR from a source RPM that contains the source archive and the vendored crates (`cargo vendor`); (b) `cargo-generate-rpm` from the release binary: COPR cannot take binary RPMs, so this would need an own repository; (c) an official Fedora package with `rust2rpm`: every crate must be packaged in Fedora (Q-125 (c), not chosen).
2. `.deb`: (a) `cargo-deb` from `[package.metadata.deb]`; (b) a `debian/` directory with `debhelper`: more files, needs a Debian build environment.
3. Tarball: a script that packs the release binary with man page, udev rule and licenses.

## Decision

1 (a), 2 (a), 3; all three packages are built by `scripts/package-linux.sh`, which the release workflow and CI call.

- The RPM is built with Fedora's Rust (the MSRV, NFR-03), natively by COPR for both architectures; the release workflow builds the source RPM in a Fedora 45 container and also its binary RPM, as a check. No debuginfo subpackage. `%udev_rules_update` reloads the rules.
- The `.deb` and the tarball contain the same release binary, built natively on `ubuntu-24.04` and `ubuntu-24.04-arm` (glibc 2.39), checked against NFR-15. Maintainer scripts reload the udev rules and apply them to plugged-in printers.
- `cargo-deb` and `rpmbuild` are build tools of the release, not dependencies of the program; NFR-11 does not apply to them (as `cargo-cyclonedx`).

## Consequences

- The version in `packaging/rpm/pt-print.spec` follows `Cargo.toml`; `scripts/release.sh` sets both, a test checks it (FR-INS-05).
- The source RPM is large (about 45 MB) because `cargo vendor` takes the crates of all platforms.
- The COPR build (`copr-cli build scit0/pt-print`; the Fedora account is `scit0`, as `scito` was taken) is started by the workflow `copr.yml` when the owner publishes the release (changed 2026-12-20, Q-165; before, the owner started it by hand). The GitHub repository therefore holds a COPR API token as secret `COPR_CONFIG`: it is valid for the whole COPR account and expires after 180 days, so it must be renewed (README "COPR").
- `copr.yml` also adds the chroots of new Fedora versions, every week and with every release (Q-166). Not chosen: Rawhide chroots with "follow Fedora branching" (failures on Rawhide would make releases fail) and Packit (one more service with access).
- The RPM binary differs from the binary of tarball and `.deb` (other Rust and glibc); both are built from the same tag.
