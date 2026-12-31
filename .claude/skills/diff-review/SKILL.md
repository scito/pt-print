---
name: diff-review
description: Reviews a single change of pt-print (uncommitted changes, a commit or a commit range) against the project rules, i.e. specification, design rules D1–D16, tests and documentation, and reports verified findings. Use it whenever the user asks to review a diff, a change, a commit or a branch ("Änderungen prüfen", "Diff reviewen", "Commit prüfen"), or before committing a larger change, even if the skill is not named. Not for the whole project (use code-health).
argument-hint: "[commit or range, e.g. HEAD~3..HEAD]"
context: fork
agent: general-purpose
---

# Diff review of pt-print

Check one change for errors and for violations of the project rules. Only analyse and report; change code only when the user picks a finding afterwards.

## Limits

- Nothing runs against a printer: no `cargo test -- --ignored`, no `--cut`, no real print. It uses up tape.
- Do not read `docs/erweiterungen.md`, so do not search `docs/` recursively; name the documents.
- When running the program, set `HOME` and `XDG_CONFIG_HOME` to an empty temporary directory. Otherwise the configuration of the owner changes the result.
- Do not commit or push.

## 1. Determine the change

Requested scope: $ARGUMENTS

- A range (`A..B`): `git diff A..B` and `git log A..B`. A single commit: `git show <commit>`.
- No scope: `git status --short`, `git diff HEAD` and the content of the untracked files. If there are no changes, take the last commit.

Say in the report which scope was reviewed.

## 2. Read the context

- The code around every changed place, and the callers of changed functions; the diff alone is not enough.
- The affected FR/NFR in `docs/specification.md`.
- The sections of `docs/code-style.md` that apply; for Rust code always "Design" (D1–D16). This skill does not repeat the rules.

## 3. Check

- **Correctness:** wrong results, edge cases, lost errors, changed behaviour that the change does not mention.
- **Specification:** behaviour, message texts, stdout/stderr and exit codes as specified. A change of behaviour also changes the specification; open points are a `Q-nn` in chapter 16, not a silent decision.
- **Design rules:** new violations only, most often D1 (knowledge about an option at a second place), D3 (silent `_ =>`) and D15 (fix for only one of USB, Bluetooth, `lp`, file and preview).
- **Layers and platforms:** the rules in `AGENTS.md`, "Workspace layout"; `cfg` only in transports.
- **Protocol:** command bytes and limits have a reference to a section of the Brother reference (NFR-13).
- **Tests:** every changed or new FR has a test that would fail without the change. Changed snapshots and golden images are intended; those of `print_jobs.rs` change only with FR-OUT, FR-CUT or FR-PRN.
- **Documentation:** README (with the comparison table), man page, architecture, `AGENTS.md` and `docs/dependencies.md`, as far as the change affects them. Generated files are regenerated, not edited by hand.

If it helps to confirm a finding, run single tests. For a refactoring of uncommitted changes, `.claude/skills/code-health/scripts/compare.py` shows whether messages, exit codes and images stayed the same (about 30 s, never prints).

## 4. Verify the findings

Try to disprove each finding in the code: is the case caught elsewhere, can the input occur at all, was it like this before the change? Keep it only with a concrete failure scenario or a named rule that is violated. Drop matters of taste and everything `cargo fmt` or `clippy` reports. List errors that existed before the change separately.

## 5. Report

Answer in the language of the user, the most severe finding first:

- **Severity:** error, rule violation or note
- **Place:** link to file and line
- **Problem:** one sentence, with the FR/NFR ID or design rule
- **Scenario:** input or state, and the wrong result
- **Fix:** proposal, with its complexity as in `AGENTS.md`, "Analyses and proposals"

End with what was checked by running it and what only by reading. If there are no findings, say so and do not invent any.
