# 0010 Default font Roboto

- Status: accepted
- Date: 2026-12-04
- Requirements: FR-TXT-03, FR-MD-07, NFR-02, Q-11, Q-45

## Context

The C version uses DejaVu Sans. Labels should be shorter without looking condensed (similar to Arial Nova). Tests need a font in the repository.

## Decision

`Roboto` as default font and `Roboto Mono` for inline code (Apache-2.0; Fedora packages `google-roboto-fonts`, `google-roboto-mono-fonts`). Both are shipped under `tests/fonts/` with their licence for system-independent golden images.

## Consequences

About 14 % shorter labels than DejaVu Sans at the same tape width. Deliberate deviation from the C version (NFR-01).

## Update 2026-12-29: Roboto 3.016

Roboto 2.138 of the Fedora package (2017) is replaced by 3.016 of the project `googlefonts/roboto-3-classic` (OFL-1.1 instead of Apache-2.0; 24 more characters, none less). The release has the static files with and without hinting instructions; `pt-print` uses those without:

- They go through the automatic hinter as 2.138 did, so labels stay almost the same (mostly 0–2 px in length, up to 5 px with frames). `● ○ ■` come from Roboto now and are smaller than those of the Noto fonts.
- The files with instructions demand whole pixel sizes (`head` flags bit 3, FR-TXT-06): 11 pt becomes 28 instead of 27.5 px, and the automatic font size uses the tape less well (598 instead of 615 px in one example). At 6 pt their stems are uneven.

`scripts/deps.sh status` reports new versions.

The default is `auto`: the embedded Roboto and Roboto Mono, also if they are installed (Q-222). Before, an installed font took precedence, so labels depended on the version of the distribution. `--font Roboto` still chooses the installed one, with all its weights; `auto` returns to the default. Rejected: the embedded fonts always first, as installed weights such as `Roboto:light` could not be chosen then.
