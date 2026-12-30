---
name: code-health
description: Checks the pt-print code against the design rules D1–D16 and looks for errors, duplicated knowledge, asymmetries and stale documentation; reports refactorings by benefit, risk and consequences. Use it whenever the user asks for a code review of the whole project, a health check, technical debt, refactoring or simplification ideas ("Code prüfen", "Vereinfachungen", "Inkonsistenzen"), at the end of a milestone and before a release, even if the skill is not named. Not for reviewing a single diff or pull request.
---

# Code health of pt-print

The goal is simpler and more robust code with the same behaviour. The rules are in `docs/code-style.md`, section "Design" (D1–D16); read it first, this skill does not repeat it. Only analyse and report. Change production code only when the user picks a refactoring afterwards.

## Limits

- Nothing runs against a printer: no `cargo test -- --ignored`, no `--cut`, no real print. It uses up tape.
- Do not read `docs/erweiterungen.md`, so do not search `docs/` recursively; name the documents.
- When running the program, set `HOME` and `XDG_CONFIG_HOME` to an empty temporary directory. Otherwise the configuration of the owner changes the result.
- Try things out in a copy in the scratchpad (`git archive HEAD | tar -x -C <dir>`), not in the working tree. Do not commit or push.

## 1. Measure

```sh
.claude/skills/code-health/scripts/health.py --clippy        # about 15 s, afterwards less
.claude/skills/code-health/scripts/health.py --list 'force by hand'   # the places of one metric
```

To see whether a change keeps the behaviour, compare with the last commit (about 30 s, `--ref` for another one; it never prints):

```sh
.claude/skills/code-health/scripts/compare.py                # or --only=<part of a command line>, --all
```

`WORSE` marks a number above `baseline.json`. Look at the places before judging: the patterns are simple text searches, so a hit is a hint and not a finding, and a number that fell may only mean that the code is written differently.

## 2. Read what changed

```sh
base=$(git log -1 --format=%H -- .claude/skills/code-health/baseline.json)
git diff --stat "$base" -- ':(glob)crates/*/src/**'
```

The steps of a milestone update the baseline too: at its end take the commit before its first step as `base`.

Read the changed production files completely and check them against D1–D16. The metrics do not cover D4, D5, D8, D12 and D15 at all. If the user asks for a full analysis, read all crates from the bottom up: transport, protocol, render, core, CLI.

## 3. Look for errors

Errors in this project were nearly always differences between two paths that should do the same. So compare in pairs, with the specification as the reference:

| Compare | Example of a real error |
|---|---|
| command line and configuration file | a range checked only for the command line |
| USB, Bluetooth, `lp`, file, preview | a limit handled in only one of them |
| one label, several, copies, strips (`--cut-every`), series | no progress line with strips |
| with and without `--compress`, `--high-resolution`, `-f` | `--debug` hid one kind of raster line only |
| text, Markdown, `--upright`, `--rotate`, flag | a rule applied in one layout only |
| similar options | the same word accepted by one and refused by the other, against FR-CLI-10 |

Then try the limits: 0, the largest `u32` and one more, leading zeros, empty text, upper case, a file that cannot be written. Look for arithmetic with user values that can overflow (D2).

## 4. Prove every error

An error counts only if it was seen. Write a temporary test in the copy, `crates/pt-print/tests/zz_probe.rs`, with `mod common;`, `CliRunner` and `MockTransport`, and give it its own `CARGO_TARGET_DIR`. `tests/compress.rs` shows how a print is recorded, `tests/preview_image.rs` how the preview is. Then read the section of the specification: what it demands is no error, and what it leaves open is a question `Q-nn` for chapter 16, not an error. Mark what could not be tried as "not verified".

## 5. Report

Compare with `references/backlog.md`: keep its IDs, drop what is done, add what is new. Answer in the language of the user:

1. Result in two or three sentences: better or worse than last time, and what to do first.
2. Refactorings of complexity **high**, each with a simpler alternative and a recommendation (AGENTS.md, "Analyses and proposals").
3. Proven errors: how to trigger, what happens, what the specification demands (ID), place.
4. Table of the refactorings: ID, what, benefit, risk, consequences (golden images, help, documents, public API), `Complexity: <level> – <reason>`.
5. Order: errors first with a test each, then small changes that make the later ones easier.

A refactoring is worth proposing if it removes places that must be changed together. Two similar pieces that change for different reasons (`Bitmap` in render, `RasterImage` in protocol, NFR-12) stay separate.

## 6. Keep the check useful

- Update `references/backlog.md`: remove what is done, add new findings with their evidence.
- `health.py --clippy --update-baseline` after an improvement, so that it cannot be lost again. If a number got worse, update only if the user accepts it.
- A new kind of error that a text search can find becomes a metric in `health.py`; a new general lesson becomes a rule in `docs/code-style.md`. Propose both, and remove metrics that only produce noise.
