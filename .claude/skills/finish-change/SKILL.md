---
name: finish-change
description: Finishes a completed change of pt-print, i.e. runs the checks, commits the change, runs code-review high with automatic fixes (only a report for the protocol and transport crates), commits the fixes separately and then runs diff-review over both commits. Use it whenever a change to Rust code is complete and would otherwise be committed ("Änderung abschliessen", "fertig, committen"), even if the skill is not named. Not for changes that only touch documents or configuration, and not for unfinished intermediate states.
argument-hint: "[subject of the commit]"
---

# Finish a change of pt-print

Run the steps in this order, each one only after the previous one has finished. Run the skill once per change: no second round for the corrections.

Subject of the commit, if given: $ARGUMENTS

## Limits

- Nothing runs against a printer: no `cargo test -- --ignored`, no `--cut`, no real print.
- Do not push, do not amend and do not rewrite commits.
- Commit only files of this change. Leave other uncommitted changes alone and name them in the summary. If they are in the same files, ask the user before step 2.

## 1. Check

`cargo fmt --all --check`, and the `cargo test` and `cargo clippy` commands as in `AGENTS.md`, "Commands"; for code of the transports or with `cfg` also the clippy command for Windows. If something fails, stop and report it; nothing is committed.

## 2. Commit the change

Note the commit before the change: `git rev-parse HEAD`, called `BASE` below. Commit the change with a Conventional Commit message that names the FR/NFR IDs.

## 3. Search for bugs

Call the skill `code-review` with `high --fix BASE..HEAD` (`BASE` as a commit hash). If it runs in the background, wait for its result; do not change files in the meantime. Check that the review covered this range; if not, say so in the summary.

If `git diff --name-only BASE..HEAD` lists a file in `crates/pt-print-protocol/` or `crates/pt-print-transport/`, leave out `--fix` for the whole change: call `high BASE..HEAD`, skip steps 4 and 5 and put the findings into the summary. Errors there are hard to see without a printer, and protocol details only come from the Brother reference (NFR-13).

## 4. Check the corrections

- Read `git diff`. Take back a correction that contradicts the specification or changes behaviour beyond the bug, and report it.
- Take back a correction in `crates/pt-print-protocol/` or `crates/pt-print-transport/` and report its finding instead.
- Run the checks of step 1 again. Take back a correction that breaks them.
- Do not accept changed snapshots or golden images; report them.
- Take back only edits of the review, never other uncommitted changes of the user.

## 5. Commit the corrections

Only if any are left: a separate commit, e.g. `fix: corrections after the code review (FR-…)`.

## 6. Check the project rules

Call the skill `diff-review` with `BASE..HEAD`, so that it covers both commits, and wait for its report. It only reports: do not fix its findings on your own.

## 7. Summary

In the language of the user: the commits, the corrections taken over and taken back, the findings of `code-review` that were not fixed, and the findings of `diff-review`. The user decides about the findings; what they pick becomes a further commit.
