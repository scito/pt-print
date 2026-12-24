# 0008 argp-compatible command line with `clap`

- Status: accepted
- Date: 2026-12-04
- Requirements: FR-CLI-01…11, NFR-01, NFR-12

## Context

`pt-print` keeps the command line of `ptouch-print` (GNU argp): short and long forms, unambiguous abbreviations of long options, aliases, last value wins, print commands keep their order, `strtol` numbers, syntax errors exit 64, validation errors `pt-print: <text>: <strerror>` exit 1. New: positional arguments are text; by their extension images (`.png`) or text files (`.txt`, `.md`), and `-` is stdin (FR-CLI-01, Q-178).

## Options

1. Own parser.
2. `clap` derive.
3. `clap` builder API.

## Decision

`clap` builder API (derive cannot express the order across different options):

- `infer_long_args` for abbreviations, `alias` for `--fontsize`, `--fontmargin`, `--writepng`.
- `args_override_self` so the last value of a global option wins.
- Print commands (`-t`, positional, `-n`, `-i`, `-I`, `-c`, `-p`) as `Append` arguments; the order comes from `ArgMatches::indices_of`. `-c` is an `Append` argument without value, because `Count` keeps only the last index.
- Switch pairs (`-m`/`--no-markdown`, …) compare their last index.
- `allow_hyphen_values` on value options, so `-t -5V` works like getopt.
- Help and version are rendered by `clap`; `--usage` and `--list-supported` are own flags.
- Errors are reformatted to `pt-print: <message>` plus the hint to `--help`/`--usage`, exit 64.

The CLI only maps syntax to `pt_print_core::Arguments`; all rules are in `pt_print_core::resolve`.

## Consequences

- Help text layout differs from argp (allowed, NFR-01: texts may improve).
- `clap` error texts differ from argp (`unexpected argument` instead of `unrecognized option`); scripts must rely on exit codes.
- Update (Q-96): numbers are no longer read like `strtol` and an unknown `-a` value is an error; both are parsed strictly like the new options (FR-CLI-10).
- Update (Q-159): the groups of `--help` follow the way to the label (FR-CLI-05) and no longer those of argp; the definition in `args.rs` has one `next_help_heading` per group.
