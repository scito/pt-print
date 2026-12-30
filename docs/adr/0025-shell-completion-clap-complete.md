# 0025 Shell completion answered by the program with `clap_complete`

- Status: accepted
- Date: 2026-12-29
- Requirements: FR-EXT-12, NFR-11, NFR-12, Q-228, Q-239

## Context

The Tab key shall complete options, fixed values and values known only at run time: fonts, paired printers, serial numbers.

## Options

1. Finished scripts, generated with `clap_complete` during development: stable, but without values at run time.
2. Finished scripts with own shell code for each shell that calls `pt-print`.
3. The program answers the shell, with `clap_complete` and its feature `unstable-dynamic`.

## Decision

Option 3, with the exact version `=4.6.12`. Bash, Zsh and Fish; PowerShell since 2026-12-30 (Q-239).

- Zsh and Fish use the adapters of `clap_complete`; ours only removes the quotes of the words before.
- Bash has its own adapter: that of `clap_complete` inserts values with blanks without quotes and does not complete words with `:` or `=`, such as Bluetooth addresses.
- PowerShell has its own adapter too: that of `clap_complete` passes the command line to `Invoke-Expression`, so that a Tab runs `(…)` and `$(…)` in it, and inserts values with blanks without quotes. Ours passes the words in an environment variable, as Windows PowerShell 5.1 loses empty arguments and quotes. The same script serves version 7 and 5.1; replacing the global `TabExpansion2` for the suggestions that 5.1 leaves out after `-` was rejected, as it affects all commands.

## Consequences

- The program grows by 127 kB (Linux x86_64). The only new transitive crate is `is_executable`.
- The feature may change in any release: an update of `clap_complete` is made by hand and checked with `crates/pt-print/tests/completion.rs`, which loads the files of the packages in the three shells, and `completion_powershell.rs`.
- `clap_complete` removes the variable `COMPLETE` with `unsafe` code of its own, before the program starts a thread. The project's own code stays without `unsafe`.
- Values that take longer than 0.5 s are missing without a message.
