# 0009 Configuration file: TOML under the XDG config directory

- Status: accepted
- Date: 2026-12-04
- Requirements: FR-CFG-01…04, FR-CLI-11

## Context

Users want defaults for global options (font, transport, Bluetooth address, …) without typing them every time.

## Decision

- File `$XDG_CONFIG_HOME/pt-print/config.toml` (default `~/.config/pt-print/config.toml`), located with `etcetera`; `--config <file>` and `--no-config`.
- Format TOML, read with `toml` + `serde` (`deny_unknown_fields`); keys are the long option names.
- Precedence: built-in defaults < file < command line; `--no-<switch>` turns a switch from the file off.
- Parsing and checking are pure functions in `pt-print-core`; the CLI only finds and reads the file.

## Consequences

- Combination checks refer to the command line; a transport from the file counts like one given on the command line as long as the command line names none.
- Implemented in M6; in M1 the CLI passes empty values and only checks `--config` with `--no-config`.
- M6: the file is parsed into a `toml::Table` and every key is checked by hand instead of deriving `serde::Deserialize` with `deny_unknown_fields`: the messages of FR-CFG-04 name the key (`unknown key 'x'`, `invalid value for 'x'`), which serde's messages do not do in this form, and no `serde` derive is needed. `toml` runs with the features `std`, `parse`, `serde` only.
