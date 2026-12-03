@AGENTS.md

## Additions for Claude

- Before a change, read the affected sections of `docs/spezifikation.md` and name the FA/NFA IDs in your answer.
- Run the specification challenge (NFA-09) chapter by chapter; add questions as `Q-nn` to chapter 16 instead of answering them yourself.
- Do not run anything against the printer (hardware tests, real prints, `--cut`) without explicit approval: it uses up tape.
- Project-wide settings live in `.claude/settings.json` (committed), personal ones in `.claude/settings.local.json` (not committed).
