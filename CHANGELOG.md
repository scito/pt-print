# Changelog

All notable changes are documented here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [SemVer](https://semver.org/).

## [Unreleased]

### Added

- `\uHHHH` and `\u{H…}` in texts are replaced by the Unicode character with this code point, in every shell: `pt-print '10 k\u03a9'` (FR-TXT-01b, Q-211). In `ptouch-print` they stay text.
- Symbols such as `→`, `✓`, `⚠` or `🔒` print with every font: characters missing in the chosen font come from the built-in Noto Sans Symbols 2, Noto Sans Math and Noto Sans Symbols, before they were an empty box (FR-TXT-03, Q-213). The program grows by 0.9 MB.
- Emoji such as `🔋`, `💡` or `✅` print in black with every font, from the built-in Noto Emoji (FR-TXT-03, Q-215). Composed emoji such as `👨‍👩‍👧` and flags are one character; skin tones are left out (Q-216). The program grows by 1.3 MB.
- Characters such as `₂`, `℃` or `⅓`, which Roboto Mono lacks, come from Roboto, also in inline code (FR-TXT-03, Q-217).
- `--symbol-fonts` chooses the fonts for characters the font lacks, in this order: `--symbol-fonts 'Segoe UI Emoji,auto'`; `auto` stands for the built-in fonts (default). Key `symbol-fonts` (FR-TXT-03, Q-218).
- Overview of about 2,300 built-in symbols and emoji as they print, with names to search for: [docs/symbols.md](docs/symbols.md) (NFR-07, Q-220).
- `--list-symbols <word>` finds built-in symbols by English words and shows them with their `\u` code: `pt-print --list-symbols battery`; without a word it shows the groups, with the name of a group its symbols, with `-f` all symbols. The columns symbol, code, name and group are separated by tabs; `-v`/`--verbose` adds the search words (FR-INF-03, Q-221, Q-235).
- `--list-fonts [<word>...]` lists the fonts for `--font`, `--code-font` and `--symbol-fonts` on every platform: `pt-print --list-fonts mono` shows those with `mono` in the name. One line per family, with `-f` also its members such as `Noto Sans Mono Black`; tabs separate the name, the scripts, the group (e.g. `handwriting`), `mono` or `proportional`, the weights and `built-in` or `installed`, with `-v` also the font file. Words with a colon filter: `:mono`, `:handwriting,decorative`, `:thai`, `:chars=ÄÖÜ`; without a filter for the script only fonts for Latin letters and symbols, `:all` for all (FR-EXT-13, Q-229, Q-235, Q-236).
- `-P` with `--list-symbols <word>` and `--list-fonts` also shows the entries in a picture as they print, in the size of `-s` (default 11 pt); `--list-symbols -f -P` shows all symbols by group; for fonts by group with an example text or that of `-t`: `pt-print --list-fonts -P -t 'Rack 3'` (FR-EXT-15, Q-231, Q-235, Q-236).
- `--require-tape <mm>` prints only if a tape of this width is in the printer, e.g. in scripts: `pt-print --require-tape 12 'Rack 3'`; with another tape or heat shrink tube it stops with exit code 1 before anything is printed (FR-EXT-10, Q-226).
- `--sequence <from>:<to>[:<step>]` prints one label per number, which replaces `{n}` in texts, QR codes and image paths: `pt-print --sequence 01:24 'Port {n}'`. An automatic font size is the same on all labels; an error names the number at which the series stopped (FR-EXT-08, Q-223, Q-224).
- `--data <file>` prints one label per row of a table with tab-separated values, whose first line names the columns: `pt-print --data devices.tsv '{name}\n{ip}' -Q '{url}'`; values print as they are, also with `-m` and `--latex` (FR-EXT-09, Q-223, Q-225).
- `--image-threshold <percent>` sets the luminance below which a dot of an image is black: `pt-print --image-threshold 80 -I light-logo.png`; larger is darker, the default 50 prints as before. Key `image-threshold` (FR-EXT-11, Q-227).
- `--dither` prints the gray tones of images as a pattern of dots, e.g. for photos: `pt-print --dither -I photo.png`; `--image-threshold` then makes them darker or lighter. With `--high-resolution`, `--dither=fine` prints a finer pattern, in which dark tones become black; the default is `--dither=pairs`. Key `dither` (FR-EXT-11, Q-227, Q-234).
- `--list-bluetooth` shows the paired Bluetooth printers with their addresses for `-B` (Linux; FR-EXT-14, Q-230).
- `-B auto` prints to the only paired Bluetooth printer and takes the model from its name; the same with `transport = "bluetooth"` without `bt-address` in the configuration file, until now an error (Linux; FR-EXT-16, Q-230).
- The Tab key completes options, values and file names in Bash, Zsh, Fish and PowerShell, also fonts, paired Bluetooth printers and serial numbers; the packages install it, for PowerShell and `cargo install` see "Shell completion" in the README (FR-EXT-12, Q-228, Q-239).
- Text from right to left, e.g. Farsi, Arabic or Hebrew, prints in the right order with joined letters, also mixed with Latin text and numbers, and is aligned right without `-a`; it needs a font with these letters: `pt-print --font Vazirmatn 'پرینتر HP'`. `--direction auto|ltr|rtl` (key `direction`) sets the base direction. Not with `-m` and formulas (FR-EXT-18, Q-237).
- `--no-<switch>` also with the short option of the switch: `--no-8` is `--no-chain`; likewise `--no-A`, `--no-F`, `--no-H`, `--no-M`, `--no-m`, `--no-P`, `--no-q`, `--no-r` and `--no-W` (FR-CLI-01, Q-209).
- `scripts/deps.sh status` also shows built-in fonts with a newer release (NFR-11).
- `--show-config` shows the effective configuration as TOML for the configuration file: the values of the file and the command line, with `-v` all keys with their defaults (FR-CFG-05, FR-EXT-19).
- `-v` shows a line for every strip of `--cut-every` that is printed at once: `printed copies 1-2 of 4` (FR-EXT-19, Q-243).
- `--version -v` shows the Git commit and its date, also in packages built from a source archive (FR-CLI-05, Q-254).
- `--below` puts the next text, image, drawing or QR code below the previous one, e.g. a text below an icon: `pt-print -I icon.png --below WLAN`; `--below=4` or `--below=30%` sets the height of its row, `--row-gap` the space between the rows (key `row-gap`; FR-OUT-11, M17.2, Q-257, Q-258, Q-260).

### Changed

- `--font`, `--code-font` and `--font-size` are settings like `-a` (FR-CLI-03, Q-212): with `--multi-label` they apply to the following texts, so one label can have several fonts and sizes. Before an `-n` they apply from this line on: `pt-print --multi-label -t Title -s 8 -n Subtitle` (Q-214). Without `--multi-label`, different values are an error; before, the last one won.
- A character that neither the font nor the built-in fonts have is an error, `no glyph for '字' (U+5B57) in font 'Roboto'`, instead of an empty box without a message; with `-f` a warning (FR-TXT-03, FR-CLI-14, Q-210). Invisible characters such as the variation selector in `⚠️` are left out.
- The built-in Roboto is version 3.016 instead of 2.138 (FR-PLT-03, ADR 0010); its license is OFL-1.1 instead of Apache-2.0. Letters differ by single dots; `● ○ ■` now come from Roboto and are smaller than before.
- The built-in Roboto and Roboto Mono are the default also if these fonts are installed, so labels look the same everywhere (FR-TXT-03, FR-PLT-03, Q-222). `--font Roboto` chooses the installed font; `--font auto` and `--code-font auto` the built-in one, also with styles (`auto:bold`) and in the configuration file.
- The error `no media (no tape or cover open)` also says what helps: close the cover, and if the error remains, switch the printer off and on (FR-STS-01, Q-233).
- `-P` without output (`--tape-width` or `--force-tape-width` without `-w`) no longer waits for Enter and needs no terminal, so it also works in scripts. The temporary image stays for the viewer; the next preview deletes those older than a day (FR-PRV-01, Q-238).
- Arabic letters that the font lacks are an error, `no glyph for …`, instead of single letters from the built-in Noto Sans Math, which do not join (FR-TXT-03, FR-EXT-18).
- `scripts/check.sh` repeats the errors of the failed checks at the end, with the log file in `target/check/` and the command to run the check again, and shows the failed tests of all test programs; it and `scripts/build.sh` end with a colored line that says whether they succeeded (NFR-02).
- `scripts/deps.sh update --no-check` only updates `Cargo.lock` and the versions in `docs/dependencies.md`; the build scripts use it with `--update` (on Windows the same steps), so that their tests no longer fail after an update (NFR-11).
- `--force-tape-width` takes at most 1000 px, `--lp-width-px` and `--lp-dpi` at most 2400, also in the configuration file: `invalid value for …`, exit 1. Much larger values aborted the program, because the image did not fit into the memory (FR-CLI-02, FR-LP-01, FR-CFG-02, Q-249)
- The PT-P710BT and PT-P750W get the settings for chain printing and the margin in every page (`ESC i K`, `ESC i d`), as the Brother reference demands, instead of relying on defaults of the printer, and with `--chain` the last page ends the job (`1A`); the labels stay the same (FR-PRN-02, FR-PRN-04, FR-PRN-05, NFR-13, Q-255, ADR 0027).
- `scripts/build.sh`, `scripts/build-macos.sh` and `scripts/build-windows.ps1` no longer update the dependencies, so the version of a build from a commit does not end with `-dirty`. With the new option `--update` (`-Update`) they do, and commit the update if the checks pass; a hint at the end shows it. `--no-update` (`-NoUpdate`) is gone (NFR-11).
- `-a left` and `-a right`, also as `align` in the configuration file, place the shorter content of `--overlay` at the start or end of the longest one, until now it was always centered; labels with both look different. `-a center` or no `-a` prints as before (FR-OUT-10, M17.1, Q-259).
- The preview names the sizes of elements on top of each other (`--overlay`) in the order of the command line, until now by where they start along the tape (FR-PRV-01, Q-262).

### Fixed

- Three or more contents of different lengths with `--overlay` are each centered on the longest one; the first ones could be 1 dot beside the middle (FR-OUT-10)
- Text without ink, e.g. `pt-print -r ' '`, prints nothing with `-r` and `--rotate-repeat`, as without them; until now it printed up to 37 cm of blank tape after more than a minute (FR-LAY-06, FR-LAY-07, Q-248). With `--fixed-length` it stays blank tape of this length.
- The warning about the closest font and, with `--debug`, `using font file` are also shown if `--max-length` or `--fixed-length` reduces the font size; until now they were missing (FR-TXT-03).
- `--cut-every` with an invalid value shows it as given, `'0100'` instead of `'100'` (FR-OUT-05).
- `--debug` with `--compress` no longer prints a line for every empty raster line (FR-PRN-08, Q-59).
- `copies` and `timeout` in the configuration file have the range of the command line: more than 4294967295 is an error, before such a number of copies printed one label (FR-CFG-02).
- `-P` with a very large number of copies and `--cut-every` shows the right length (FR-PRV-01).
- `--font`, `--code-font` and `--symbol-fonts` with a name such as `Noto Sans Mono Black` print in this style, not in Regular; labels with such a font look different. If no installed font has the name itself, the closest one of its family is used with a warning (FR-TXT-03, Q-232).
- `-W` with a text whose lines do not fit across the tape: `<n> lines do not fit on a tape of <px> px` instead of `word '' is longer than …` (FR-LAY-05).
- A font in color such as Noto Color Emoji no longer prints empty spaces: characters it has only in color count as missing and come from the built-in fonts (FR-TXT-03, Q-218).
- `--font 'Noto Emoji'` is found although Noto Color Emoji is installed too; the built-in font stands in, also with weights such as `:bold` (FR-PLT-03, Q-218).
- A formula that is only space, e.g. `--latex -t '-$\,$'`, no longer moves the text across the tape (FR-TXT-07, FR-TEX-03).
- Text without ink in several columns, e.g. `pt-print --vertical --column-gap 1 ' ' -n ' '`, prints nothing; until now the search for the font size practically did not end (FR-LAY-09, Q-251). With `--fixed-length` it is blank tape of this length.
- `--rotate-repeat --angle 180` with a text longer than `--fixed-length` names this option in the message, not `--max-length` (FR-LAY-07)
- A word that is too long for a flag label (`-F -W`) is reported as `word '<word>' is longer than half of the flag: …`, as a text without `-W`, not with `--max-length` (FR-LAY-08, Q-250)
- The preview of a series shows the labels of the first 5 records also if some of their labels are empty; it could show up to 10 records (FR-EXT-08)
- A status with a wrong identifier while printing is reported as `invalid status header`, not as `read error: got 32 instead of 32 bytes` (FR-STS-02)
- `--font 'auto code'` is an error like every unknown name, `font 'auto code' not found`, exit 1; it chose the built-in Roboto Mono (FR-TXT-03). An unknown style of `--code-font` is named as given, also in bold or italic code (FR-MD-07).
- The preview says `no auto cut` for several copies or labels on printers that get no command for it, such as the PT-P700; it said `auto cut` (FR-PRV-01)
- A QR code in an element with `--overlay` keeps its distance of 4 modules to the line of the frame also if `--no-frame` or `--frame` stands between `--overlay` and its content; it was 1 module between two `-p`, so such labels get a little longer (FR-OUT-09, FR-QR-01, Q-88)
- `-C` with `--chain`, and the cut before strips with `--auto-cut --chain`, no longer ask models without reference profile such as the PT-D460BT for chain printing, with which the printer does not cut; not tested on such a printer (FR-CUT, Q-256).
- Long labels no longer end with `timeout while waiting for printing to complete` although they print: the program waits longer than 30 s, depending on the length (FR-STS-02).
- `--fixed-length 1000` and `--max-length 1000` print; they gave 7087 px, one more than the maximum of 7086 px, and so the error `label is too long` (FR-LAY-01, FR-PRN-06).
- `-W` with longer texts takes seconds instead of minutes: 80 words with `--max-length 400` about 4 s instead of 54 s; the labels stay the same (FR-LAY-05).
- A Bluetooth port that another program has open is no longer reported as `device not found` on Windows and macOS; the message has the text of the system, e.g. `Access is denied.` (FR-PLT-02).
- Scaled images with transparency no longer get dark dots at their edges, from the invisible color of transparent pixels (FR-IMG-04, FR-EXT-11). Single dots of such labels change.
- `--show-config` with `--debug`, `-v` or `-q` shows `quiet` and `debug` as they are in effect; with the other one in the configuration file the output was not a valid configuration (FR-CFG-05).
- If `lp` or writing a PNG fails in the middle of a series, the jobs already queued (`request id is …`) and the files already written are shown (FR-LP-01, FR-OUT-02).
- `\u005c` before a formula prints a backslash with `--latex` without `-m`; it vanished and the formula was printed as text (FR-TXT-01b).
- Markdown images with a file URL such as `![](file:///C:/labels/logo.png)` load on Windows (FR-MD-05).
- Markdown images with an encoded file URL load, e.g. `![](file:///tmp/my%20logo.png)` as copied from a browser; a file name with a real `%20` needs `%2520` there, or its path without `file://` (FR-MD-05, Q-261).
- `--max-length` and `--fixed-length` in px count raster lines also with `--high-resolution` and `-r`, `--rotate-repeat` or `--vertical`: `-H -r --fixed-length 200px` cut lines off, `--max-length 200px` gave labels of up to 400 px. With a length in mm such labels could be one raster line too long (FR-PRN-07, FR-LAY-06, FR-LAY-07, FR-LAY-09).
- `--frame=lines` around an image lower than the tape also prints the line at the bottom (FR-OUT-09).
- `-M` stands at the edges of the tape also if the label only has an image that is lower; the marks were drawn onto the image (FR-MRK-03).
- `-M` is 1 mm long also with `--high-resolution`; it was 2 mm (FR-MRK-03, FR-PRN-07).
- The preview shows the whole width of the tape also if the first label only has an image that is lower, and such an image in the middle of the tape, as it is printed; later, higher labels ran out of the tape (FR-PRV-01).
- `--vbox cap` and `--vbox font` with `-r`, `--rotate-repeat` or `-F -r` print descenders and high accents in full size; until now most such words failed with `could not estimate needed font size` or were too small (FR-LAY-06, FR-TXT-07). With `--rotate-repeat` and `--vbox cap` the font size is smaller where the copies would overlap (FR-LAY-07). If lines overlap at every size, the message is `could not estimate needed font size`, no longer `2 lines do not fit on a tape of 1048576 px`.
- Lines from right to left in a flag label (`-F`) are aligned right also with `--data` or `--sequence` and `--latex` (FR-EXT-18, FR-LAY-08).
- Texts with Windows line breaks (CRLF) on the command line, e.g. from a PowerShell script, print with every font; with most fonts they failed with `no glyph for '\r'` (FR-TXT-01).
- A tab in a text prints as a space with every font; with the built-in Roboto it vanished, `Name:<tab>Max` printed `Name:Max`, with most other fonts it was an error (FR-TXT-01, Q-263).
- A short `--max-length` or `--fixed-length` on wide tape takes about a second instead of 10 s and more; the labels stay the same (FR-LAY-02, FR-LAY-04).
- If stdout cannot be written (`> /dev/full`), an error of the printer or of the label is still shown and keeps its exit code, and a label that was printed or written gives exit code 0 instead of 1, also with `--debug`; an error keeps its exit code also if stderr cannot be written (chapter 10, Q-267).
- An error of `lp` names the record also if a series (`--sequence`, `--data`) has only one label: `stopped at line 2 (1 of 1)` (FR-EXT-08, FR-LP-01).
- A build from a source archive that is unpacked inside another Git repository shows the version of `pt-print`, not one of that repository (NFR-03).
- Over Bluetooth, printers without Brother reference profile such as the PT-D460BT (not the PT-P910BT, PT-E310BT and PT-E560BT, which send no status by default) are waited for after every page, not only after the last one, so an open cover or the end of the tape on a later page is reported; not tested on such a printer (FR-STS-02, Q-265).
- An error that printers such as the PT-P700 or PT-P900 report before the next page ends the job with its message and exit code 2, and a series names the label before; it was ignored (FR-PRN-02, Q-265).

## [0.3.1] - 2026-12-28

### Added

- `-s` as short option of `--font-size`: `pt-print -s 8.5 Text` (FR-CLI-02, Q-208).
- `--usb-serial auto` uses the first USB printer found, as without the option, and so replaces a `usb-serial` of the configuration file (FR-EXT-02, Q-207).

### Changed

- `scripts/deps.sh update` and `upgrade` ask whether to commit the changes when the checks passed; `--no-commit` turns the question off (NFR-11).

### Fixed

- `docs/config.example.toml` and the list of keys in the README contain all configuration keys; 16 were missing in the example, e.g. `valign`, `invert`, `high-resolution` and `usb-serial` (FR-INS-03, FR-CFG-02).

## [0.3.2] - 2026-12-28

No notable changes.

## [0.3.1] - 2026-12-28

No notable changes.

## [0.3.0] - 2026-12-28

### Added

- `--frame[=<style>]` and `--no-frame` (configuration key `frame`; FR-OUT-09, M12.7, Q-179): one frame around the following content, `square` (default), `round`, `double`, `dashed` or `lines` (only at the top and bottom, e.g. between two symbols); `--frame-stroke` sets the thickness of the lines (default 2 px).
- `--frame=thick-thin`, `thin-thick`, `thick-thin-round` and `thin-thick-round` (FR-OUT-09, M12.8, Q-183): frames of a thick and a thin line, the outer one named first, with square or rounded corners; `--frame-stroke` sets the thickness of the thin line, the thick one is twice as thick.
- `--draw-svg-path <data>` draws symbols and small schematics from SVG path data (FR-EXT-06, M12.6, Q-172, Q-173, Q-176). For the following drawings, `--draw-viewbox` sets the area that is scaled to the height of the tape (default: the bounding box of the path), `--draw-stroke` the thickness of the lines (default 2 px) and `--draw-fill` fills them, e.g. for icons. A path outside the area is an error, with `-f` it is clipped with a warning.
- Publishing a release starts the COPR build of the RPMs for Fedora (workflow `copr.yml`, FR-INS-05, Q-165); `scripts/release.sh` shows until when the COPR API token is valid. README: new chapter COPR.
- New Fedora versions get their RPMs automatically: `copr.yml` checks every week and with every release for new versions and adds their chroots in COPR (`scripts/copr-chroots.sh`, FR-INS-05, Q-166).
- `--text-file <file>` prints the text of a file, `-` reads it from stdin: `hostname | pt-print --text-file -` (FR-TXT-08, Q-177). `-` given twice for stdin is an error (V40).
- Text files as positional arguments: `pt-print address.txt`; a Markdown file (`.md`, `.markdown` and similar) switches on `-m`. `-` reads text or a PNG image from stdin: `hostname | pt-print -` (FR-CLI-01, Q-178).
- README: how to print SVG, PDF, JPEG and other formats through a pipe (`-I -`, in Markdown `![](-)`); the help of `-i` and `-I` mentions `-` for stdin (FR-IMG-03).
- README: badges for CI, macOS, COPR, coverage, license, release, Rust version and operating systems (NFR-07, Q-180). CI measures the coverage of the badge and fails below 80 % of the lines (NFR-02); the macOS jobs have their own workflow `macos.yml`.
- `cm` as a unit of all lengths, also in the configuration file: `--pad 1.5cm` (FR-CLI-13, M13.1, Q-200).
- Words as values can be abbreviated as long as they are unambiguous: `-a r`, `--valign t`, `--frame=r`. `auto` leaves the choice to the program and replaces a value of the configuration file: `--font-size`, `--text-threshold`, `--margin` and `--timeout`; `none` is the same as 0 for `--timeout` and `--cut-every`. `--qr-ecc` takes `low`, `medium`, `quartile` and `high`, in any case (FR-CLI-10, M13.1, Q-187).
- `--tape-width <mm>` (FR-OUT-02, M13.3, Q-190): PNG and preview without a printer as if this tape were inserted: 3.5, 6, 9, 12, 18, 21, 24 or 36, for the PT-P710BT or the printer of `--model`.
- `-P` with `--tape-width` or `--force-tape-width` and without `-w` only shows the label, Enter closes the preview (FR-PRV-01, M13.3, Q-190).
- `--margin` and `--feed` with `-w` add the margins to the PNG as white columns; the configuration key `margin` does not (FR-OUT-02, M13.3, Q-191, Q-199).
- `--ligatures all` (configuration key `ligatures`) also sets the optional ligatures of a font, e.g. `ff` and `st` in Roboto; the default `standard` is as before (FR-TXT-06, M13.8, Q-202).
- `--overlay` draws the next text, image or other content on top of the previous one, centered on it; `--overlay=white` cuts it out in white, e.g. a text in a filled drawing (FR-OUT-10, M13.6, Q-196, Q-197).

### Changed

- `--help` no longer shows `--feed`, the `ptouch-print` name of `--margin <px>px`; the option still works (FR-CLI-05, Q-205).
- **Breaking:** all texts, images and other content of a call form one label, and settings such as `-a`, `--invert`, `--frame` or `--max-length` apply to the whole label, wherever they stand: `pt-print 'A\nBBBB' -a c` centers the text, before it had no effect. Several labels with `-C` between them, or settings that change within a label, need the new `--multi-label` (configuration key `multi-label`, `--no-multi-label`); without it they stop with an error that names the option (FR-CLI-03, FR-CUT, V44, V45, M13.5, Q-194, Q-195).
- The preview `-P` shows the piece of tape from cut to cut in color, in original size and magnified: margins before and after the label, the strip at the edge of the tape, `--vmargin`, blank tape at the start or after a short label, cuts of `-C`, the open end with `--chain`, scales in cm and a header with tape, printer, resolution and lengths (FR-PRV-01, M13.4, Q-192, Q-193, Q-198).
- The preview also names the tape used with all copies, the colors of text and tape, above each text its font size, above each QR code the size of its modules, and marks what `-f` cut off and where the PT-P710BT loses a raster line with automatic cutting (FR-PRV-01, M13.7, Q-192, Q-193, Q-201).
- A `transport` in the configuration file no longer makes `--force-tape-width` an error, it has no effect with it (V11, M13.3, Q-190).
- The program is smaller: 5.5 instead of 9.8 MB on Linux x86_64. It is optimized for size, and the embedded fonts are compressed (NFR-15, FR-PLT-03, M13.2, Q-189).
- **Breaking:** the value `normal` of `--line-spacing`, `--line-gap` and `--column-gap` is now called `auto`, also in the configuration file (FR-CLI-10, M13.1, Q-187).
- **Breaking:** the configuration keys `max-len` and `fixed-len` are unknown keys; use `max-length` and `fixed-length` (FR-CFG-02, M13.1, Q-186).
- `--max-len` and `--fixed-len` are now called `--max-length` and `--fixed-length`, also in messages, and so are the configuration keys (FR-CLI-08, FR-CFG-02, Q-182). On the command line `--max-len` and `--fixed-len` still work, as abbreviations.
- **Breaking:** a QR code with modules of only 1 px (0.14 mm at 180 dpi) is an error, with `-f` a warning: `QR code modules are only 1 px (0.14 mm), may be hard to scan` (FR-QR-01, FR-CLI-14, Q-181). This applies to every QR code on 3.5 and 6 mm tape.
- QR codes get larger where the white around them suffices as quiet zone: the margins of `--vmargin`, the strip at the edge of the tape and the space inside a frame count for it. On 12 mm tape the code of a short URL has 3 instead of 2 px per module (FR-QR-01, Q-181).
- **Breaking:** the positional argument `-` reads stdin, and positional arguments ending in `.txt`, `.md` or a similar Markdown extension are files. Such texts are given with `-t`: `pt-print -t -`, `pt-print -t example.md` (FR-CLI-01, Q-178).
- **Breaking:** `--vmargin` always counts from the edge of the tape, also without `--full-width`; before, it was added there to the strip that is not printed. A margin gets smaller by this strip: on 12 mm tape `--vmargin 1` leaves 1 mm white instead of 1.6 mm, on 24 mm tape the least margin is 3 mm. A smaller `--vmargin` other than 0 is an error with a hint to `--full-width` where it helps, with `-f` a warning (FR-CLI-14, Q-168). For labels as before, add 0.6 mm on 12 mm tape and 3 mm on 24 mm tape. Labels without `--vmargin` do not change (FR-OUT-06, Q-167).

### Fixed

- With a bottom margin of `--vmargin` the label was printed too low by half of this margin, and its PNG was lower than the tape (FR-OUT-06).

## [0.2.6] - 2026-12-20

### Changed

- `scripts/release.sh --force` also replaces an existing tag of the latest version; new changelog entries move into its section.
- Homebrew: the formula `pt-print` installs the finished program instead of building it; the new formula `pt-print-source` builds from source. Both are updated when a release is published (FR-PLT-06, Q-162).

### Fixed

- Windows: `--list-ports` and the port list after errors mark Bluetooth ports and show the direction: `COM3 (bluetooth, outgoing)` is the port to print with (FR-PLT-02, Q-163).
- Windows: the incoming port of a paired printer is refused at once with the port list; before, `pt-print` hung for two minutes (FR-PLT-02, Q-164).

## [0.2.5] - 2026-12-20

### Added

- Releases contain a tarball with the finished program for macOS on Apple Silicon (`pt-print-<version>-macos-arm64.tar.gz`, not notarized) with SBOM and checksum (FR-PLT-06, Q-161).
- `scripts/build.sh --clean` deletes all build output (`cargo clean`), `--clean-dev` only the debug build (`cargo clean --profile dev`).

### Changed

- `--help`, the man pages and the option tables of the README show the options in new groups that follow the way to the label: content, text format, text layout, label, printing and cutting, output and preview, printer connection, configuration, information and messages (FR-CLI-05, Q-159). The command line itself is unchanged. "Usage" in the README has the same order.

### Fixed

- Installation with Homebrew: the command in the README failed. The repository is now its own tap: `brew tap scito/pt-print https://github.com/scito/pt-print`, then `brew install scito/pt-print/pt-print`; the formula moved to `HomebrewFormula/` (FR-PLT-06, Q-160).
- README: what to do if the printer cannot be paired on macOS (FR-PLT-02).
- README and release notes name the right COPR repository for Fedora: `scit0/pt-print` (FR-INS-05).

## [0.2.4] - 2026-12-20

### Added

- `--latex` and `--no-latex` (configuration key `latex`; FR-TEX, M12.5, Q-156, Q-157): LaTeX formulas between `$` in texts, also together with `-m` (`-m` alone does not switch them on), e.g. `'$R_1 = 10\,\mathrm{k}\Omega$'`. They stand on the baseline of the line in the size of the text; strokes are at least 1 dot thick. `\n` does not split a line inside a formula, `\$` is the character `$`. Not with `-W` (V39) and `--vertical` (V36). Set with RaTeX and the built-in KaTeX fonts (ADR 0019); without `\ce` and colors.

### Changed

- `scripts/release.sh` asks at the end whether to push the branch and the tag (`[Yn]`); `--no-push` suppresses the question and pushes nothing.
- The notes of a GitHub release are generated with an introduction, the changes including the merged pull requests and a link to the commit log, and the installation for every system (`scripts/release-notes.sh`, FR-PLT-06).

### Fixed

- Windows: `pt-print.exe` starts without the Visual C++ Redistributable. The C runtime is linked statically; before, the program ended without any output (`0xC0000135`) if `VCRUNTIME140.dll` was missing (NFR-15, Q-158, ADR 0020).

## [0.2.3] - 2026-12-19

No notable changes.

## [0.2.2] - 2026-12-19

No notable changes.

## [0.2.1] - 2026-12-19

### Fixed

- `pt-print` compiles on macOS; the bus number of a USB printer comes from the IOKit location ID (FR-PLT-01, FR-USB-01).

## [0.2.0] - 2026-12-19

### Added

- `--vertical` and `--no-vertical` (configuration key `vertical`; FR-LAY-09, M12.4, Q-155): order-dependent like `-r`; the following text blocks are set with upright letters one below the other along the tape, every line a column. `--line-spacing`, `--line-gap`, `--tight-lines`, `--vbox` and `--line-distribution` act on the distance of the letters, `--column-gap <length>` (configuration key `column-gap`, default half the font size) sets the space between the columns; `-a` places shorter columns along the label, `--valign` the columns across the tape; `--angle 270` turns the other way. Not with `-r`, `--rotate-repeat`, `-W`, `-F`, `-m` (V36) and `--angle 180` (V38). The message of V33 names `--vertical` too.
- `--full-width` and `--no-full-width` (configuration key `full-width`; FR-OUT-08, M12.3, Q-154): the label uses the whole width of the tape up to its edges instead of the print area of the Brother reference (12 mm: 84 instead of 76 dots), for text, images, QR codes, marks, `--vline` and `--invert`; `--vline` and the black ground of `--invert` are printed 2 dots beyond each edge. Off by default; on 24 mm tape nothing changes; models without Brother reference and tapes of unknown width get a warning; not with `-L` (V10).
- `--invert` and `--no-invert` (configuration key `invert`; FR-OUT-07, M12.2, Q-153): order-dependent like `--vmargin`; the following texts, images, padding and `--vline` are printed white on black over the whole print width. QR codes and cut marks are never inverted, the margins of the printer stay white.
- `--vline[=<length>]` (FR-MRK-04, M12.1, Q-152): a vertical line over the height of the label, 1 px or the given length along the tape (mm or px, the value only with `=`); repeated lines join without a gap. A length outside 0.1–100 mm or 1–1000 px is an error (V35).
- `--compensate-cut` and `--no-compensate-cut` (configuration key `compensate-cut`; FR-PRN-10, M9.12, Q-150): with automatic cutting the PT-P710BT loses about one raster line 22.7 mm after the cut, where it stops to cut, so a stroke there gets thinner (also with `ptouch-print` and Brother Design&Print). The option sends this line twice, with `--high-resolution` two lines. Off by default; other models get a warning. README: cause and alternatives.
- `-F`/`--flag`, `--no-flag`, `--cable-diameter <length>`, `--fold-marks`/`--no-fold-marks` (configuration keys `flag`, `cable-diameter`, `fold-marks`; FR-LAY-08, M11.11, Q-130, Q-148): order-dependent like `-a`; the following text blocks (also `-m`) become flag labels for cables, `--max-len` or `--fixed-len` long: the text in each half (as large as the half allows, with `-W` wrapped), the wrap area π · `--cable-diameter` (without it a tenth of the length) in the middle, fold marks 0.3 mm wide at the inner ends of the halves. `-a left` puts both copies at the outer ends, `right` at the inner ends; with `-r` they are turned towards the middle and placed by `--valign`. A copy longer than its half: `text '…' is longer than half of the flag: …` (`-f` cuts it); no space left: `flag label of … is too short for a wrap area of …`. Errors: without a length (V16), with `--rotate-repeat` (V17), flag options without `-F` (V19), with `--angle` (V34). The `--cable-diameter-mm`/`-inches` options of `pt-p710bt-label-maker` are replaced by `--cable-diameter`.
- `-r`/`--rotate`, `--rotate-repeat`, `--angle 90|180|270|-90` and `--no-rotate`, `--no-rotate-repeat` (configuration keys `rotate`, `rotate-repeat`, `angle`; FR-LAY-06, FR-LAY-07, M11.10, Q-134, Q-147): order-dependent like `-a`; the following text blocks (also `-m`) are laid out unrotated and turned counterclockwise. With 90 and 270 the block is as large as the tape width allows, compact along the label, at most `--max-len` or exactly `--fixed-len` long (`--valign` places the lines along it); 180 turns a normal text block. `--rotate-repeat` repeats it along `--max-len` or `--fixed-len`, the copies continue the line spacing, the last one is cut. `-R` of `pt-p710bt-label-maker` is dropped. Errors: both for a block (V15), `--rotate-repeat` without a length (V16), with `-W` (V18), `--angle` without a rotated block (V33).
- `-W`/`--wrap` and `--no-wrap` (configuration key `wrap`; FR-LAY-05, M11.9, Q-132, Q-146): order-dependent like `-a`; the lines of the following text blocks are wrapped at spaces into `--max-len` or `--fixed-len` as large as possible: every number of lines is tried with the font size search of FR-TXT-04, the lines are balanced (the widest line as narrow as possible), hard lines stay apart; a word longer than the length even at `--min-font-size`: `word '…' is longer than --max-len: …` (`-f` cuts it). Without `--max-len`/`--fixed-len` (V16) and with `-m` (V20) an error.
- `--fixed-len <length>` (configuration key `fixed-len`; FR-LAY-04, M11.8, Q-130, Q-145): order-dependent like `-a`; every following text block becomes a segment of exactly this length: the automatic font size is limited as with `--max-len`, then the block is padded with white by `-a`; too long: `text '…' is longer than --fixed-len: …` (`-f` cuts it); `none` switches it off. Together with `--max-len` for the same block an error (V32).
- `--max-len <length>`, `--max-font-size <pt>` and `--min-font-size <pt>` (configuration keys `max-len`, `max-font-size`, `min-font-size`; FR-LAY-01–03, M11.7, Q-130, Q-133, Q-137, Q-144): order-dependent like `-a`; `--max-len` makes the automatic font size of the following text blocks smaller until each is at most that long (`text '…' is longer than --max-len: …` if not, `-f` cuts it), the font size limits bound the automatic search, which starts at `--min-font-size` (default 4); `none` removes a limit. `--min-font-size` larger than `--max-font-size` is an error (V31).
- `--tight-lines` and `--no-tight-lines` (configuration key `tight-lines`; FR-TXT-07, M11.6, Q-128, Q-143): the lines of the following texts stand closer, descenders may reach down to the capitals of the next line, so the automatic font size gets larger; if a dot would be printed by two lines, the automatic size is reduced, with `--font-size` it is the error `lines <i> and <j> overlap` (`-f`: a warning). Together with `--line-spacing` or `--line-gap` an error (V30).
- `--vmargin <length>` and `<top>:<bottom>` (configuration key `vmargin`; FR-OUT-06, M11.5, Q-128, Q-142): margins at the top and bottom edge for the following texts, images and QR codes; order-dependent like `-a`. `--margin` takes two values `<before>:<after>` as well (`ESC i d` gets the smaller one, the rest are white raster lines).
- `-f`/`--force` (FR-CLI-14, M11.4, Q-131): an image higher than the tape, a text block higher than the tape with `--font-size`, overlapping lines and a Markdown rule over a line become warnings (`warning: …, clipped`), and the label is produced clipped; text is placed by `--valign` before it is cut. No configuration key; the automatic font size is unchanged.
- Q-140 (FR-TXT-07, FR-MD-04): where lines may overlap (`--vbox cap`, `--line-spacing`/`--line-gap` below the line height), a Markdown horizontal rule must not overlap a text line either: the automatic size gets smaller, with `--font-size` the message is `horizontal rule overlaps line <i>`.
- `--measure-extra <characters>` (configuration key `measure-extra`; FR-TXT-07, Q-141): characters added to the measuring text of `--vbox measure`, e.g. `--measure-extra ÄÖÜ`, so texts with these characters keep the baseline and size of texts without (the font gets slightly smaller). Global, at most 100 characters; default none.
- Q-139 (FR-TXT-07): lines may touch: `lines <i> and <j> overlap` (with `--line-spacing`/`--line-gap` and with `--vbox cap`) now means that a dot is printed by two lines, dots side by side are allowed, so `cap` keeps a larger size.
- `--vbox ink|measure|font|cap` (configuration key `vbox`; FR-TXT-07, M11.3, Q-127, Q-128): what a line measures for the automatic font size and the position. `ink` (default) is the behaviour of `ptouch-print`; with `measure`, `font` or `cap` all lines of a block have the same box, so texts of the same size stand on the same baseline, also next to each other and across labels. `cap` measures the capitals: text gets larger, descenders and accents lie outside the box, and the automatic size is reduced until they stay on the tape. Like `-a` it applies to the following texts.
- Vertical placement of the lines of a text block (FR-TXT-07, M11.2, Q-128): `--line-distribution around|evenly|between|stack` (default `around`, as `ptouch-print`), `--valign center|top|bottom`, `--line-spacing <factor>` (0.5–5, times the line spacing of the font) and `--line-gap <length>` (0–20 mm or 0–300 px); like `-a` they apply to the following texts (configuration keys `line-distribution`, `valign`, `line-spacing`, `line-gap`), also with Markdown. The automatic font size makes the lines fit with the chosen distance; lines whose dots touch stop with `lines <i> and <j> overlap`. `--valign top`/`bottom` set the lines as a compact block at that edge and take priority over `--line-distribution` (`evenly` and `between` are then ignored with a warning); `normal` resets `--line-spacing` and `--line-gap` (Q-138). Between a text and its `-n` they are an error, as `-a` (V26, message now names the option).
- No limit of 4 lines per text block any more (FR-TXT-01, M11.1, Q-135): the tape width limits the number through the font size; if the lines do not fit even at 4 pt, the message is `<L> lines do not fit on a tape of <px> px` (one line: `could not estimate needed font size` as before). `ptouch-print` allows at most 4 lines (`Only up to 4 lines are supported`).
- Font sizes with decimals (FR-TXT-04, M9.11, Q-129): `--font-size` and the configuration key `font-size` take points with up to two decimal places, with `.` or `,` (e.g. `8.5`), 0.01–144; 0 stays automatic. The automatic font size is searched in whole points as in `ptouch-print` and then to 0.1 pt, so text can get slightly larger (e.g. three lines on 12 mm tape: 9.9 instead of 9 pt). Messages show the size with a point (`setting font size=8.5`), whole sizes as before.
- `--text-threshold <1-100>` (configuration key `text-threshold`; FR-TXT-06, M9.10, Q-126, ADR 0017): the coverage in percent from which a dot of text is black, default 44; smaller values print heavier. The default is 36 with `--high-resolution` (device test T2); a given value applies unchanged in both resolutions.

### Changed

- `--info` shows the information and the names of the errors also if the printer answers with an error status, e.g. with the cover open (`error = 0x0001 (no media)`); before, it stopped with `no media`. Without a tape it no longer prints `unknown tape width of 0mm, please report this.` `-w` with the tape width from the printer continues if the status contains a known width. When printing stops, the message is now `no media (no tape or cover open)`, because the PT-P710BT reports an open cover this way (FR-STS-01, FR-INF-01, Q-151).
- `--chain` waits for "printing completed" on the PT-P710BT and PT-P750W (FR-STS-02, M9.9, Q-118, ADR 0018), so commands can follow each other without a pause; before, the next one failed with `timeout (1 sec) while waiting for status response`. Errors while the chained label is printed now give exit 2. The bytes sent are unchanged.
- `--font-margin` (alias `--fontmargin`) and the configuration key `font-margin` are removed: using them is an error that names `--vmargin` (V29, M11.5, Q-128).
- An image (`-i`) higher than the tape is now an error for every output, also with `-w`: `image '<file>' is higher than the tape: <h> px, tape <N> px` (FR-IMG-01, M11.4); before, only printing failed. `--force` is now `-f` and no longer an abbreviation of `--force-tape-width`; write at least `--force-`.
- Text is rasterized like `ptouch-print` (libgd with FreeType): glyph outlines and hinting with `skrifa` (normal hinting, as FreeType `FT_LOAD_DEFAULT`), glyphs on whole dots, coverage threshold 44 % instead of 50 %. Labels are printed as heavy as with `ptouch-print` (Arial Nova 8: 1699 dots as `ptouch-print` instead of 1462); the automatic font size can differ by one.

- Linux packages (FR-INS-05, M10, Q-125, ADR 0016): the release contains a tarball and a `.deb` for x86_64 and aarch64 and a source RPM from which COPR builds the RPMs for Fedora 45; all install binary, man page and udev rule. `scripts/package-linux.sh` builds them locally, CI on every push. README: new chapter Installation (prebuilt packages), the former one is now Building.
- Dependabot: daily update PRs for Cargo dependencies and GitHub Actions (NFR-11).
- Build scripts that update the dependencies, run the checks and build the release: `scripts/build.sh` (Linux and Windows via MinGW, `--install`, `--install-user`), `scripts/build-windows.ps1`, `scripts/build-macos.sh`.
- `scripts/deps.sh` (`status`, `update`, `upgrade`, `msrv`) and `scripts/build.sh --outdated`/`--upgrade`; the test `nfr_11_dependencies_documented` keeps `docs/dependencies.md` in step with `Cargo.lock`; Dependabot patch and minor updates are merged automatically when CI is green.
- `scripts/check.sh` runs all CI checks locally with a summary; `scripts/release.sh` makes the release commit, the tag and the version bump.
- Release workflow: SBOM per Windows ZIP (CycloneDX), `SHA256SUMS`; the release is created as a draft.
- Windows: `pt-print.exe` carries a VERSIONINFO resource with product name, description and version, an icon and an application manifest (`asInvoker`, UTF-8 code page, long paths) (NFR-PLT-02, `winresource`, ADR 0015); CI and the release workflow check the version information.
- `scripts/release.sh`: the tag annotation holds the changelog entries of the release (`-m` to replace, `-e` to edit); the draft release uses it as release notes.
- SPDX license identifiers in all source files, `REUSE.toml` and `LICENSES/` (REUSE 3.3), `reuse lint` in CI.
- README: comparison with `ptouch-print` and `pt-p710bt-label-maker`, updating dependencies, releases.
- `--halfcut` (configuration key `halfcut`, `--no-halfcut`; FR-PRN-09, M9.6, Q-113): `ESC i K` bit 2, the printer cuts the tape between labels but not its backing; also between the sections of `-C`. Only models with a half cutter according to their Brother reference (new device flag `HC`: PT-P750W, PT-P900, PT-P900Wc, PT-P950NW, PT-P910BT, PT-E310BT, PT-E560BT); other models, also the PT-P710BT, get a warning (`ptouch-print` sends it to every model). Not with `-L` (V10).
- `--usb-serial <serial>` (alias `--serial`, configuration key `usb-serial`; FR-EXT-02, M9.7, Q-112) selects one of several USB printers by its serial number; `--list-connected` (now `--list-connected-usb`) lists the connected printers with their serial numbers, as `ptouch-print`. The serial number comes from the enumeration on Linux and macOS and from the device path on Windows; the comparison ignores case. Not with `-B`, `--bt-port`, `-L` or `--force-tape-width` (V28).
- `--compress` (configuration key `compress`, `--no-compress`; FR-PRN-08, M9.5, Q-119): sends the raster lines of the PT-P710BT and PT-P750W with real TIFF PackBits compression and `Z` (`5A`) for empty lines, per Ref. 4 "M", "G", "Z"; fewer bytes, useful over Bluetooth (device test P2: 2515 instead of 9069 bytes, same print). Off by default, so the bytes stay those of `ptouch-print`; other models get a warning; not with `-L` (V10).
- `--cut-every <n>` (configuration key `cut-every`, 0–99; FR-OUT-05, M9.4, Q-114, Q-121, Q-123): with `--copies`, cut only after every n copies; `0` never between copies. The PT-P710BT and PT-P750W print every strip as one page with auto cut between the strips (Q-149), so the blank tape between cutter and print head comes only once, at the start; strips longer than 1000 mm are printed as separate pages, one job per strip (device test A3). The PT-P900 family, PT-E310BT and PT-E560BT use `ESC i A` (flag `CA`), the other models end a strip with `1A`. `--precut` (or `-C` at the start) with strips of several copies cuts the blank tape off before the first strip; models without Brother reference make a blank cut of its own for it, as the standalone `-C`; with `-C` sections every copy is cut as before; not with `-L` (V10).
- `--mirror` (configuration key `mirror`, `--no-mirror`; FR-OUT-04, M9.3, Q-117): mirrors every label along the tape, e.g. for clear tape read through a window; done when rendering, so `-w`, `-L`, the preview and every printer model show the same mirrored image; with `-C` every section on its own.
- `--feed <dots>` as in `ptouch-print` (FR-PRN-05, M9.2, Q-107): the same as `--margin <dots>px`, with its limits and checks (2–127 mm or 14–900 px, `--feed 0` is an error); of `--margin` and `--feed` the last one wins.
- `--high-resolution` (alias `--hires`, configuration key `high-resolution`, `--no-high-resolution`; FR-PRN-07, M9.8, Q-111, Q-122): twice the resolution along the tape (180 × 360 dpi, PT-P900 family 360 × 720 dpi) with `ESC i K` bit 6. Unlike `ptouch-print` the label keeps its length: texts are rasterized finer, images, QR codes and cut marks keep their size, lengths in mm stay, `--margin` counts dots at the higher resolution (28–1800 px). Models without high resolution in their Brother reference get a warning; the PT-P900 family and the PT-E560BT need laminated tape. `-w` writes the PNG with 360 × 180 dpi, the preview shows the real proportions; not with `-L` (V10).
- Maximum label length (FR-PRN-06, M9.1, Q-120): a label longer than 1000 mm (500 mm on heat shrink tube) is an error before anything is sent to the printer, exit 1; `-w`, `-L` and the preview show a note.
- Minimum status timeout per device (`min_timeout_s` in the device table, Q-110): without `--timeout` and without the configuration key `timeout`, the PT-E560BT waits up to 10 s for the status, as it stays busy about 2.2 s after a label (as `ptouch-print`); an explicit value always wins.
- udev rule: members of the group `lp` may use the printers as well, e.g. a service such as a web interface or print server (`GROUP="lp"`, as `ptouch-print`; Q-109).
- PT-2430PC: `--precut` works (flag `PC`, as `ptouch-print`, tested there on the device; Q-108).

### Changed

- Option names (Q-124): `--bluetooth-address` is now `--bt-address` (configuration key `bt-address`); `--precut` is now `-A`/`--auto-cut` (alias `--precut`, configuration key `auto-cut`, `--no-auto-cut`); `--list-connected` is now `--list-connected-usb` (alias `--list-connected`). New short options: `-8` for `--chain`, `-H` for `--high-resolution`, and `-B` for `--bt-port` on Windows and macOS (on Linux `-B` stays `--bt-address`). The old configuration keys `bluetooth-address` and `precut` are unknown keys now.
- README: the options of all platforms in one overview, generated per group, with the platforms of options that exist only on some of them.
- `--copies` cuts every copy on all models (default `--cut-every 1`, FR-OUT-05, Q-123); models without Brother reference used to print all copies as one strip, as `ptouch-print` does.
- `-N`/`--bt-channel` defaults to `auto` (Q-63, FR-BT-03): without `-N` and `bt-channel` the RFCOMM channel is searched (channels 1–30); a channel number skips the search. Before, the default was channel 1.
- Markdown (`-m`) simplified (M8.2, FR-MD-08): only inline formatting, images, escapes and horizontal rules. Markers open and close only at word boundaries (`5*3*2`, `foo**bar**baz` stay text); links, autolinks, entities and inline HTML are literal text; block syntax needs no special handling. The HTML5 entity table is gone; parser and table shrink from about 2,900 to about 400 lines.
- The MSRV follows the Rust version Fedora 45 ships as stable update (NFR-03, Q-104); the CI job MSRV reads it from `Cargo.toml`.

## [0.1.0] - 2026-12-05

### Added

- Printers PT-P900 (`04f9:2083`), PT-P950NW (`04f9:2086`) and PT-P910BT (`04f9:20c7`) with the values and flags of the PT-P900Wc, per the Brother raster command reference PT-P900/P900W/P950NW/P910BT (untested; Q-99). `docs/brother-references.md` lists the Brother raster references per model.
- Minimum tape length per device (`min_tape_cmm` in the device table, Q-103): the minimum label length of `--info`, the preview and printing now also appears for models whose Brother reference gives a value (PT-H500, PT-E500, PT-P700: 24.5 mm; PT-P900 family: 27 mm; PT-E310BT, PT-E560BT: 24.7 mm) and names that length instead of a fixed 24.5 mm. The margin counted is 14 dots without `--margin` (was 2 mm, i.e. 28 dots at 360 dpi) and 1 dot for `DM` models (E28).
- Cargo workspace with the layer crates `pt-print`, `pt-print-core`, `pt-print-render`, `pt-print-protocol`, `pt-print-transport` and an architecture test (NFR-12).
- Test infrastructure: `MockTransport`, `MockDiscovery`, `MockClock`, status builder and fixtures with a real PT-P710BT capture, golden-image helper, `CliRunner` (NFR-14).
- Command line with all version 1 checks (V1–V13, V21, V22), positional text arguments, `--help`, `--usage`, `--version`, `--list-supported`.
- CI workflow, `deny.toml`, runtime-library and requirement-coverage scripts.
- Documentation: README, architecture, code style, ADRs 0001–0012.
- Rendering (M2): text with up to 4 lines, automatic or fixed font size, alignment and font styles (`swash`, font lookup with `fontique`); PNG images from files or stdin, optionally scaled down; cut marks, padding and middle mark; jobs joined in command-line order.
- PNG output with `-w` (1-bit palette with resolution) and `--force-tape-width`; `printing '<file>' requires X.X mm of tape`.
- Test fonts (Roboto) and golden images for text, images and marks.
- Protocol layer (M3) per the Brother raster command reference: typed commands with an annotating decoder, PackBits, raster lines, status evaluation, a print session whose type state forbids commands while printing; reference profile for PT-P710BT/PT-P750W and the C version's device-flag profile for all other models.
- USB transport with `nusb` (no libusb); printing with `--copies`, `--chain`, `--precut`, `--margin`; `--cut`; `--info`; `-w` with the tape width read from the printer.
- Annotated byte stream snapshots (`insta`) and PackBits property tests (`proptest`).
- Markdown with `-m` (M4): own inline parser (CommonMark 0.31 inline elements plus `~~` and `++`, ADR 0004) with bold, italic, underline, strikethrough, inline code in `--code-font`, images, links, entities and escapes; horizontal rules between lines.
- Test fonts Roboto Mono (OFL-1.1) and golden images for Markdown.
- Bluetooth RFCOMM with `-B` (M5, Linux, `bluer` without D-Bus): `--bt-channel`, device profile from `--model`, waiting for the end of printing; Bluetooth checklist in `docs/device-tests.md`.
- Configuration file (M6): `$XDG_CONFIG_HOME/pt-print/config.toml`, `--config`, `--no-config`, `--no-<switch>`; every key and value checked; `--debug` names the file. Commented example `docs/config.example.toml`.
- Printing via `lp` with `-L` (M6): `--lp-width-px`, `--lp-dpi`, `--lp-options` (split like a shell), image turned by 90°, `lp` output passed through.
- Preview with `-P` (M6): the label in the image viewer, `Print this image? [Y|n]` (Enter confirms), for `-w`, `-L` and printers.
- Man page `man/pt-print.1` (generated with `clap_mangen`), udev rule `udev/20-usb-pt-print-permissions.rules` (generated from the device table), README with configuration, options from `--help`, installation and troubleshooting; README examples run as tests.
- Windows and macOS (M7, chapter 18; not yet tested on a device): USB on Windows through the printer driver `usbprint` (no driver change; the only `unsafe` code, ADR 0012), Bluetooth over the serial port of the paired printer with `--bt-port` (`COM5`, `/dev/cu.…`; crate `serialport`, ADR 0014), configuration file in `%APPDATA%` and `~/Library/Application Support`, man page `man/macos/pt-print.1`. Options a platform does not have are hidden there and rejected (V25); their configuration keys are ignored.
- Bluetooth channel search with `-N auto` / `bt-channel = "auto"` (M8.1, FR-BT-03): channels 1–30, `found printer on channel <n>`.
- Quiet mode `-q`/`--quiet` (M8.3, FR-CLI-12): no notes, warnings or `lp` output on success; errors, requested output and the preview question stay; not together with `--debug` (V23); configuration key `quiet`, `--no-quiet`.
- QR codes with `-Q`/`--qrcode` (M8.4, FR-QR-01): a print command like `-t`, centred across the tape with a quiet zone of 1 module, 4 modules along the tape towards other print commands except `-p` (Q-88); `--qr-ecc L|M|Q|H` (default `M`) and configuration key `qr-ecc`; `qrcode` as a new dependency (ADR 0013), codes decoded back with `rqrr` in the tests.
- Images as positional arguments (M8.5, FR-CLI-01, Q-44, Q-73): an argument ending in `.png` (any case) is an image like `-I`; text ending in `.png` is given with `-t`.
- `--list-ports` (Windows, macOS) lists the serial ports; errors of `--bt-port` end with the list of available ports (Q-90, FR-PLT-02).
- `-a`/`--align` applies from its position on the command line to the following text blocks until the next `-a` (Q-91; in `ptouch-print` it applies to the whole label); the configuration key `align` is the alignment before the first `-a`; `-a` between a text block and its `-n` is rejected (V26).
- `-C`/`--cut` between print commands cuts there (Q-92): `pt-print a -C b` prints two labels in one print, cut between them; each section has its own middle mark, `--copies` repeats the sequence, `-w` writes one PNG per section (`x-1.png`, …), `-L` one `lp` job per section, the preview shows all sections with cut marks; `-C` at the start works like `--precut`, at the end it cuts even with `--chain`. `-C` without print commands cuts immediately as before and may now be combined with any option (Q-93): the rule V3 is gone; with `--info`, `-w` or `-L` there is no cut.
- `--pad` and `--margin` take a length in mm (default) or px (Q-94, FR-CLI-13): `-p 5`, `-p 2,5`, `--margin 2.25mm`, `-p 30px`; up to two decimal places with `.` or `,`. `--pad` 0.1–100 mm or 1–1000 px (V27), `--margin` 2–127 mm or 14–900 px (V21); invalid values are an error. Unlike `ptouch-print`, `-p 10` means 10 mm, not 10 px. The configuration key `margin` takes the same values and is now applied.
- `--info` names the error bits set, e.g. `error = 0x0008 (weak batteries)` (Q-95). The printer does not report a battery level.
- `--font-size`, `--font-margin`, `--copies`, `--timeout` and `--force-tape-width` are parsed strictly (Q-96): `12pt`, `-1`, `--copies 0` and the like are an error instead of being corrected silently as in `ptouch-print`; `-a` with an unknown value is an error instead of a warning; V2 names `--force-tape-width`.
- The preview shows the length of each label in mm and px and a note if it is shorter than the minimum; `--info` shows the minimum label length (Q-97): 24.5 mm of tape the printer feeds minus both margins, for models with Brother reference.
- Printing via USB or Bluetooth shows the same lengths and note before the first page (Q-98); not again after the preview, not with `--quiet`.
- Roboto and Roboto Mono are embedded and used when they are not installed (M7).
- CI on Linux, Windows and macOS (x86_64 and ARM64), release workflow with Windows ZIPs, Homebrew formula `packaging/homebrew/pt-print.rb`, `.gitattributes` (LF).
