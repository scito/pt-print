# Changelog

All notable changes are documented here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [SemVer](https://semver.org/).

## [Unreleased]

### Added

- Vertical placement of the lines of a text block (FR-TXT-07, M11.2, Q-128): `--line-distribution around|evenly|between|stack` (default `around`, as `ptouch-print`), `--valign center|top|bottom`, `--line-spacing <factor>` (0.5–5, times the line spacing of the font) and `--line-gap <length>` (0–20 mm or 0–300 px); like `-a` they apply to the following texts (configuration keys `line-distribution`, `valign`, `line-spacing`, `line-gap`), also with Markdown. The automatic font size makes the lines fit with the chosen distance; lines whose dots touch stop with `lines <i> and <j> overlap`. Between a text and its `-n` they are an error, as `-a` (V26, message now names the option).
- No limit of 4 lines per text block any more (FR-TXT-01, M11.1, Q-135): the tape width limits the number through the font size; if the lines do not fit even at 4 pt, the message is `<L> lines do not fit on a tape of <px> px` (one line: `could not estimate needed font size` as before). `ptouch-print` allows at most 4 lines (`Only up to 4 lines are supported`).
- Font sizes with decimals (FR-TXT-04, M9.11, Q-129): `--font-size` and the configuration key `font-size` take points with up to two decimal places, with `.` or `,` (e.g. `8.5`), 0.01–144; 0 stays automatic. The automatic font size is searched in whole points as in `ptouch-print` and then to 0.1 pt, so text can get slightly larger (e.g. three lines on 12 mm tape: 9.9 instead of 9 pt). Messages show the size with a point (`setting font size=8.5`), whole sizes as before.
- `--text-threshold <1-100>` (configuration key `text-threshold`; FR-TXT-06, M9.10, Q-126, ADR 0017): the coverage in percent from which a dot of text is black, default 44; smaller values print heavier. The default is 40 with `--high-resolution`; a given value applies unchanged in both resolutions.

### Changed

- Text is rasterized like `ptouch-print` (libgd with FreeType): glyph outlines and hinting with `skrifa` (normal hinting, as FreeType `FT_LOAD_DEFAULT`), glyphs on whole dots, coverage threshold 44 % instead of 50 %. Labels are printed as heavy as with `ptouch-print` (Arial Nova 8: 1699 dots as `ptouch-print` instead of 1462); the automatic font size can differ by one.

- Linux packages (FR-INS-05, M10, Q-125, ADR 0016): the release contains a tarball and a `.deb` for x86_64 and aarch64 and a source RPM from which COPR builds the RPMs for Fedora 45; all install binary, man page and udev rule. `scripts/package-linux.sh` builds them locally, CI on every push. README: new chapter Installation (prebuilt packages), the former one is now Building.
- Dependabot: daily update PRs for Cargo dependencies and GitHub Actions (NFR-11).
- Build scripts that update the dependencies, run the checks and build the release: `scripts/build.sh` (Linux and Windows via MinGW, `--install`, `--install-user`), `scripts/build-windows.ps1`, `scripts/build-macos.sh`.
- `scripts/deps.sh` (`status`, `update`, `upgrade`, `msrv`) and `scripts/build.sh --outdated`/`--upgrade`; the test `nfr_11_dependencies_documented` keeps `docs/dependencies.md` in step with `Cargo.lock`; Dependabot patch and minor updates are merged automatically when CI is green.
- `scripts/check.sh` runs all CI checks locally with a summary; `scripts/release.sh` makes the release commit, the tag and the version bump.
- Release workflow: SBOM per Windows ZIP (CycloneDX), `SHA256SUMS`; the release is created as a draft.
- Windows: `pt-print.exe` carries a VERSIONINFO resource with product name, description and version, an icon and an application manifest (`asInvoker`, UTF-8 code page, long paths) (NFR-PLT-02, `winresource`, ADR 0015); CI and the release workflow check the version information.
- `scripts/release.sh`: the tag annotation holds the changelog entries of the release (`-m` to replace, `-e` to edit); the draft release uses it as release notes.
- SPDX license identifiers in all source files, `REUSE.toml` and `LICENSES/` (REUSE 3.3), `reuse lint` in CI.
- README: comparison with `ptouch-print` and `pt-p710bt-label-maker`, updating dependencies, releases.
- `--halfcut` (configuration key `halfcut`, `--no-halfcut`; FR-PRN-09, M9.6, Q-113): `ESC i K` bit 2, the printer cuts the tape between labels but not its backing; also between the sections of `-C`. Only models with a half cutter according to their Brother reference (new device flag `HC`: PT-P750W, PT-P900, PT-P900Wc, PT-P950NW, PT-P910BT, PT-E310BT, PT-E560BT); other models, also the PT-P710BT, get a warning (`ptouch-print` sends it to every model). Not with `-L` (V10).
- `--usb-serial <serial>` (alias `--serial`, configuration key `usb-serial`; FR-EXT-02, M9.7, Q-112) selects one of several USB printers by its serial number; `--list-connected` (now `--list-connected-usb`) lists the connected printers with their serial numbers, as `ptouch-print`. The serial number comes from the enumeration on Linux and macOS and from the device path on Windows; the comparison ignores case. Not with `-B`, `--bt-port`, `-L` or `--force-tape-width` (V28).
- `--compress` (configuration key `compress`, `--no-compress`; FR-PRN-08, M9.5, Q-119): sends the raster lines of the PT-P710BT and PT-P750W with real TIFF PackBits compression and `Z` (`5A`) for empty lines, per Ref. 4 "M", "G", "Z"; fewer bytes, useful over Bluetooth (device test P2: 2515 instead of 9069 bytes, same print). Off by default, so the bytes stay those of `ptouch-print`; other models get a warning; not with `-L` (V10).
- `--cut-every <n>` (configuration key `cut-every`, 0–99; FR-OUT-05, M9.4, Q-114, Q-121, Q-123): with `--copies`, cut only after every n copies; `0` never between copies. The PT-P710BT and PT-P750W print one job per strip (device test A3), the PT-P900 family, PT-E310BT and PT-E560BT use `ESC i A` (flag `CA`), the other models end a strip with `1A`. `--precut` (or `-C` at the start) with strips of several copies cuts first with a blank cut of its own, as the standalone `-C`; with `-C` sections every copy is cut as before; not with `-L` (V10).
- `--mirror` (configuration key `mirror`, `--no-mirror`; FR-OUT-04, M9.3, Q-117): mirrors every label along the tape, e.g. for clear tape read through a window; done when rendering, so `-w`, `-L`, the preview and every printer model show the same mirrored image; with `-C` every section on its own.
- `--feed <dots>` as in `ptouch-print` (FR-PRN-05, M9.2, Q-107): the same as `--margin <dots>px`, with its limits and checks (2–127 mm or 14–900 px, `--feed 0` is an error); of `--margin` and `--feed` the last one wins.
- `--high-resolution` (alias `--hires`, configuration key `high-resolution`, `--no-high-resolution`; FR-PRN-07, M9.8, Q-111, Q-122): twice the resolution along the tape (180 × 360 dpi, PT-P900 family 360 × 720 dpi) with `ESC i K` bit 6. Unlike `ptouch-print` the label keeps its length: texts are rasterized finer, images, QR codes and cut marks keep their size, lengths in mm stay, `--margin` counts dots at the higher resolution (28–1800 px). Models without high resolution in their Brother reference get a warning; the PT-P900 family and the PT-E560BT need laminated tape. `-w` writes the PNG with 360 × 180 dpi, the preview shows the real proportions; not with `-L` (V10).
- Maximum label length (FR-PRN-06, M9.1, Q-120): a label longer than 1000 mm (500 mm on heat shrink tube) is an error before anything is sent to the printer, exit 1; `-w`, `-L` and the preview show a note.
- Minimum status timeout per device (`min_timeout_s` in the device table, Q-110): without `--timeout` and without the configuration key `timeout`, the PT-E560BT waits up to 10 s for the status, as it stays busy about 2.2 s after a label (as `ptouch-print`); an explicit value always wins.
- udev rule: members of the group `lp` may use the printers as well, e.g. a service such as a web interface or print server (`GROUP="lp"`, as `ptouch-print`; Q-109).
- PT-2430PC: `--precut` works (flag `PC`, as `ptouch-print`, tested there on the device; Q-108).

### Changed

- Option names (Q-124): `--bluetooth-address` is now `--bt-address` (configuration key `bt-address`); `--precut` is now `-A`/`--auto-cut` (alias `--precut`, configuration key `auto-cut`, `--no-auto-cut`); `--list-connected` is now `--list-connected-usb` (alias `--list-connected`). New short options: `-8` for `--chain`, `-H` for `--high-resolution`, and `-B` for `--bt-port` on Windows and macOS (on Linux `-B` stays `--bt-address`). The old configuration keys `bluetooth-address` and `precut` are unknown keys now.
- README: the options of all platforms in one overview, generated per group, with the platforms of options that exist only on some of them.
- `--copies` cuts every copy on all models (default `--cut-every 1`, FR-OUT-05, Q-123); models without Brother reference used to print all copies as one strip, as `ptouch-print` does.
- `-N`/`--bt-channel` defaults to `auto` (Q-63, FR-BT-03): without `-N` and `bt-channel` the RFCOMM channel is searched (channels 1–30); a channel number skips the search. Before, the default was channel 1.
- Markdown (`-m`) simplified (M8.2, FR-MD-08): only inline formatting, images, escapes and horizontal rules. Markers open and close only at word boundaries (`5*3*2`, `foo**bar**baz` stay text); links, autolinks, entities and inline HTML are literal text; block syntax needs no special handling. The HTML5 entity table is gone; parser and table shrink from about 2,900 to about 400 lines.
- The MSRV follows the Rust version Fedora 45 ships as stable update (NFR-03, Q-104); the CI job MSRV reads it from `Cargo.toml`.

## [0.1.0] - 2026-12-05

### Added

- Printers PT-P900 (`04f9:2083`), PT-P950NW (`04f9:2086`) and PT-P910BT (`04f9:20c7`) with the values and flags of the PT-P900Wc, per the Brother raster command reference PT-P900/P900W/P950NW/P910BT (untested; Q-99). `docs/brother-references.md` lists the Brother raster references per model.
- Minimum tape length per device (`min_tape_cmm` in the device table, Q-103): the minimum label length of `--info`, the preview and printing now also appears for models whose Brother reference gives a value (PT-H500, PT-E500, PT-P700: 24.5 mm; PT-P900 family: 27 mm; PT-E310BT, PT-E560BT: 24.7 mm) and names that length instead of a fixed 24.5 mm. The margin counted is 14 dots without `--margin` (was 2 mm, i.e. 28 dots at 360 dpi) and 1 dot for `DM` models (E28).
- Cargo workspace with the layer crates `pt-print`, `pt-print-core`, `pt-print-render`, `pt-print-protocol`, `pt-print-transport` and an architecture test (NFR-12).
- Test infrastructure: `MockTransport`, `MockDiscovery`, `MockClock`, status builder and fixtures with a real PT-P710BT capture, golden-image helper, `CliRunner` (NFR-14).
- Command line with all version 1 checks (V1–V13, V21, V22), positional text arguments, `--help`, `--usage`, `--version`, `--list-supported`.
- CI workflow, `deny.toml`, runtime-library and requirement-coverage scripts.
- Documentation: README, architecture, code style, ADRs 0001–0012.
- Rendering (M2): text with up to 4 lines, automatic or fixed font size, alignment and font styles (`swash`, font lookup with `fontique`); PNG images from files or stdin, optionally scaled down; cut marks, padding and middle mark; jobs joined in command-line order.
- PNG output with `-w` (1-bit palette with resolution) and `--force-tape-width`; `printing '<file>' requires X.X mm of tape`.
- Test fonts (Roboto) and golden images for text, images and marks.
- Protocol layer (M3) per the Brother raster command reference: typed commands with an annotating decoder, PackBits, raster lines, status evaluation, a print session whose type state forbids commands while printing; reference profile for PT-P710BT/PT-P750W and the C version's device-flag profile for all other models.
- USB transport with `nusb` (no libusb); printing with `--copies`, `--chain`, `--precut`, `--margin`; `--cut`; `--info`; `-w` with the tape width read from the printer.
- Annotated byte stream snapshots (`insta`) and PackBits property tests (`proptest`).
- Markdown with `-m` (M4): own inline parser (CommonMark 0.31 inline elements plus `~~` and `++`, ADR 0004) with bold, italic, underline, strikethrough, inline code in `--code-font`, images, links, entities and escapes; horizontal rules between lines.
- Test fonts Roboto Mono (OFL-1.1) and golden images for Markdown.
- Bluetooth RFCOMM with `-B` (M5, Linux, `bluer` without D-Bus): `--bt-channel`, device profile from `--model`, waiting for the end of printing; Bluetooth checklist in `docs/device-tests.md`.
- Configuration file (M6): `$XDG_CONFIG_HOME/pt-print/config.toml`, `--config`, `--no-config`, `--no-<switch>`; every key and value checked; `--debug` names the file. Commented example `docs/config.example.toml`.
- Printing via `lp` with `-L` (M6): `--lp-width-px`, `--lp-dpi`, `--lp-options` (split like a shell), image turned by 90°, `lp` output passed through.
- Preview with `-P` (M6): the label in the image viewer, `Print this image? [Y|n]` (Enter confirms), for `-w`, `-L` and printers.
- Man page `man/pt-print.1` (generated with `clap_mangen`), udev rule `udev/20-usb-pt-print-permissions.rules` (generated from the device table), README with configuration, options from `--help`, installation and troubleshooting; README examples run as tests.
- Windows and macOS (M7, chapter 18; not yet tested on a device): USB on Windows through the printer driver `usbprint` (no driver change; the only `unsafe` code, ADR 0012), Bluetooth over the serial port of the paired printer with `--bt-port` (`COM5`, `/dev/cu.…`; crate `serialport`, ADR 0014), configuration file in `%APPDATA%` and `~/Library/Application Support`, man page `man/macos/pt-print.1`. Options a platform does not have are hidden there and rejected (V25); their configuration keys are ignored.
- Bluetooth channel search with `-N auto` / `bt-channel = "auto"` (M8.1, FR-BT-03): channels 1–30, `found printer on channel <n>`.
- Quiet mode `-q`/`--quiet` (M8.3, FR-CLI-12): no notes, warnings or `lp` output on success; errors, requested output and the preview question stay; not together with `--debug` (V23); configuration key `quiet`, `--no-quiet`.
- QR codes with `-Q`/`--qrcode` (M8.4, FR-QR-01): a print command like `-t`, centred across the tape with a quiet zone of 1 module, 4 modules along the tape towards other print commands except `-p` (Q-88); `--qr-ecc L|M|Q|H` (default `M`) and configuration key `qr-ecc`; `qrcode` as a new dependency (ADR 0013), codes decoded back with `rqrr` in the tests.
- Images as positional arguments (M8.5, FR-CLI-01, Q-44, Q-73): an argument ending in `.png` (any case) is an image like `-I`; text ending in `.png` is given with `-t`.
- `--list-ports` (Windows, macOS) lists the serial ports; errors of `--bt-port` end with the list of available ports (Q-90, FR-PLT-02).
- `-a`/`--align` applies from its position on the command line to the following text blocks until the next `-a` (Q-91; in `ptouch-print` it applies to the whole label); the configuration key `align` is the alignment before the first `-a`; `-a` between a text block and its `-n` is rejected (V26).
- `-C`/`--cut` between print commands cuts there (Q-92): `pt-print a -C b` prints two labels in one print, cut between them; each section has its own middle mark, `--copies` repeats the sequence, `-w` writes one PNG per section (`x-1.png`, …), `-L` one `lp` job per section, the preview shows all sections with cut marks; `-C` at the start works like `--precut`, at the end it cuts even with `--chain`. `-C` without print commands cuts immediately as before and may now be combined with any option (Q-93): the rule V3 is gone; with `--info`, `-w` or `-L` there is no cut.
- `--pad` and `--margin` take a length in mm (default) or px (Q-94, FR-CLI-13): `-p 5`, `-p 2,5`, `--margin 2.25mm`, `-p 30px`; up to two decimal places with `.` or `,`. `--pad` 0.1–100 mm or 1–1000 px (V27), `--margin` 2–127 mm or 14–900 px (V21); invalid values are an error. Unlike `ptouch-print`, `-p 10` means 10 mm, not 10 px. The configuration key `margin` takes the same values and is now applied.
- `--info` names the error bits set, e.g. `error = 0x0008 (weak batteries)` (Q-95). The printer does not report a battery level.
- `--font-size`, `--font-margin`, `--copies`, `--timeout` and `--force-tape-width` are parsed strictly (Q-96): `12pt`, `-1`, `--copies 0` and the like are an error instead of being corrected silently as in `ptouch-print`; `-a` with an unknown value is an error instead of a warning; V2 names `--force-tape-width`.
- The preview shows the length of each label in mm and px and a note if it is shorter than the minimum; `--info` shows the minimum label length (Q-97): 24.5 mm of tape the printer feeds minus both margins, for models with Brother reference.
- Printing via USB or Bluetooth shows the same lengths and note before the first page (Q-98); not again after the preview, not with `--quiet`.
- Roboto and Roboto Mono are embedded and used when they are not installed (M7).
- CI on Linux, Windows and macOS (x86_64 and ARM64), release workflow with Windows ZIPs, Homebrew formula `packaging/homebrew/pt-print.rb`, `.gitattributes` (LF).
