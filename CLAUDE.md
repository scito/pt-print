@AGENTS.md

## Additions for Claude

- Before a change, read the affected sections of `docs/specification.md` and name the FR/NFR IDs in your answer.
- Run the specification challenge (NFR-09) chapter by chapter; add questions as `Q-nn` to chapter 16 instead of answering them yourself.
- Do not run anything against the printer (hardware tests, real prints, `--cut`) without explicit approval: it uses up tape.
- Project-wide settings live in `.claude/settings.json` (committed), personal ones in `.claude/settings.local.json` (not committed).
