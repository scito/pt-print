---
name: verify
description: Recipe to verify a change of pt-print by running the program without printing, by comparing PNG output, messages and exit codes with the version before the change.
---

# Verify pt-print without a printer

1. Build both versions; the old one from an archive, so the working tree stays as it is (`$S` is the scratchpad):
   ```sh
   cargo build -p pt-print
   mkdir -p $S/old && git archive <commit>^ | tar x -C $S/old
   (cd $S/old && CARGO_TARGET_DIR=$S/old-target cargo build -p pt-print)
   ```
2. Never print: every call has `--tape-width 12 -w <file>`, `--show-config`, or `-L` with a fake `lp`.
   Use `--no-config` or `--config <file>`, as the owner's configuration selects Bluetooth.
3. `lp`: a Bash script `lp` in a directory of its own, run with `env PATH=<that directory> pt-print --no-config -L …`,
   so the real `lp` cannot be found. Let it fail after n calls to test errors in a series.
4. Compare images with `magick compare -metric AE a.png b.png null:` (0 = equal) and look at them enlarged
   (`-filter point -resize 500%`).

Gotchas:
- A write error in a series: `mkdir w-3.png` before `-w w.png --sequence 1:4 'P{n}'`.
- Windows drives in file URLs work on Linux with a directory named `C:`; ImageMagick needs `./C:/…` or a copy with `cp`.
