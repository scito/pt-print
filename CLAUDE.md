@AGENTS.md

## Additions for Claude

- Before a change, read the affected sections of `docs/specification.md` and name the FR/NFR IDs in your answer.
- Run the specification challenge (NFR-09) chapter by chapter; add questions as `Q-nn` to chapter 16 instead of answering them yourself.
- Do not run anything against the printer (hardware tests, real prints, `--cut`) without explicit approval: it uses up tape.
- When a change to Rust code is complete, run the skill `finish-change` instead of committing directly; it commits and reviews the change (`code-review high --fix`, without `--fix` for the protocol and transport crates, then `diff-review`). Skip it for changes that only touch documents or configuration.
- To check a change in the running program without printing (`/verify`), follow the skill `verify`: it compares PNG output, messages and exit codes with the version before the change.
- The skill `code-health` checks the code against the design rules D1–D16 and looks for errors; suggest it at the end of a milestone and before a release.
- Project-wide settings live in `.claude/settings.json` (committed), personal ones in `.claude/settings.local.json` (not committed).
