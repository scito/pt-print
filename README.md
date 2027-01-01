# pt-print

[![CI](https://github.com/scito/pt-print/actions/workflows/ci.yml/badge.svg?branch=master&event=push)](https://github.com/scito/pt-print/actions/workflows/ci.yml)
[![macOS](https://github.com/scito/pt-print/actions/workflows/macos.yml/badge.svg?branch=master&event=push)](https://github.com/scito/pt-print/actions/workflows/macos.yml)
[![COPR](https://github.com/scito/pt-print/actions/workflows/copr.yml/badge.svg)](https://copr.fedorainfracloud.org/coprs/scit0/pt-print/)
[![Coverage](https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fscito%2Fpt-print%2Fbadges%2Fcoverage.json)](https://github.com/scito/pt-print/actions/workflows/ci.yml)
[![License](https://img.shields.io/github/license/scito/pt-print)](https://github.com/scito/pt-print/blob/master/LICENSE)
[![Latest release](https://img.shields.io/github/v/release/scito/pt-print?sort=semver)](https://github.com/scito/pt-print/releases/latest)<br>
[![Minimum Rust version](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fscito%2Fpt-print%2Fmaster%2FCargo.toml&query=%24.workspace.package.rust-version&label=rust&suffix=%2B&color=blue)](#building)
[![Linux](https://img.shields.io/badge/os-linux-yellow)](#linux)
[![Windows](https://img.shields.io/badge/os-windows-yellow)](#windows)
[![macOS](https://img.shields.io/badge/os-macos-yellow)](#macos)
[![Stand With Ukraine](https://raw.githubusercontent.com/vshymanskyy/StandWithUkraine/main/badges/StandWithUkraine.svg)](https://stand-with-ukraine.pp.ua)

Print labels on Brother P-Touch printers on Linux, Windows and macOS via USB, Bluetooth or CUPS (`lp`), or write them as PNG.

## About

`pt-print` is a Rust reimplementation of [`ptouch-print`](https://dominic.familie-radermacher.ch/projekte/ptouch-print/) (C) with ideas from [`pt-p710bt-label-maker`](https://github.com/jantman/pt-p710bt-label-maker) (Python). It keeps most of the `ptouch-print` command line and talks to the printer directly, so no CUPS driver is needed.

Where `ptouch-print` is *less is more*, a small, focused C program for Linux and USB, `pt-print` is *more is more*: more platforms, more ways to connect, more layout and more content, from Markdown and LaTeX to QR codes.

I own a Brother PT-P710BT label printer and wanted to use it on Linux. I built `pt-print` to meet that need, and as a learning project for agentic software development: it is developed spec-driven with Claude Code, based on a written [specification](docs/specification.md). Only the PT-P710BT has been tested on a device; see [Supported printers](#supported-printers).

If `pt-print` is useful to you too, great; if not, it was still fun to build. Feel free to use it. If you run into problems, please [open an issue](https://github.com/scito/pt-print/issues) with the output of `pt-print --version -v`. The two original projects are proven alternatives; see [Comparison with related projects](#comparison-with-related-projects).

## Features

- Text with any number of lines (as many as fit on the tape), as option (`-t`, `-n`), positional argument, file (`.txt`, `.md`) or from a pipe (`-`); inline Markdown (`-m`); LaTeX formulas (`--latex`); line placement across the tape (`--line-distribution`, `--valign`, `--line-spacing`, `--line-gap`, `--vbox`, `--tight-lines`)
- PNG images (`-i`, `-I`, or a positional argument ending in `.png`), QR codes (`-Q`), cut marks (`-c`), padding (`-p`), middle mark (`-M`)
- Printing via USB (`-U`), Bluetooth (Linux: RFCOMM with `-B`; Windows and macOS: serial port with `-B`/`--bt-port`) or a CUPS printer with `lp` (`-L`, not on Windows)
- PNG output (`-w`) and preview (`-P`) without a printer for any tape width (`--tape-width 12`), preview in the image viewer before printing
- Configuration file for defaults such as font, transport and Bluetooth address
- Roboto and Roboto Mono built in: labels with the default fonts look the same everywhere
- Symbols and emoji such as `→ ✓ ⚠ 🔒 🔋 💡` with every font: characters missing in it come from built-in Noto fonts

## Supported printers

Output of `pt-print --list-supported`; only the **PT-P710BT** has been tested on a device. Printers in P-Lite mode must be switched to "E" (or hold the PLite button for about 2 seconds).

```
Supported printers (some might have quirks)
PT-9200DX	PT-9200DX	PT-9700PC	PT-2300		PT-2420PC
PT-2450PC	PT-1950		PT-2700		PT-1230PC	PT-2430PC
PT-2730		PT-H500		PT-E500		PT-E550W	PT-P700	
PT-P750W	PT-D450		PT-D600		PT-P900		PT-P900Wc
PT-P950NW	PT-P710BT	PT-P910BT	PT-D410		PT-D460BT
PT-D610BT	PT-E310BT	PT-E560BT	
```

`pt-print --list-supported -v` shows one line per model: USB ID, resolution, print head, minimum label length and the options that only some models support, e.g.

```
PT-P710BT	04f9:20af	180 dpi	128 px	minimum 20.6 mm	--auto-cut, --high-resolution, --compress, --compensate-cut, --margin
```

## Usage

### Quick start

With a printer on USB:

```sh
pt-print --info                              # printer, tape width and colors
pt-print Hallo -c Welt                       # positional arguments are text, like -t
pt-print -a center -t $'foo\nbar'           # bash/zsh ANSI-C quoting: real line breaks
pt-print -i logo.png                         # print an image
pt-print logo.png Office                     # positional .png files are images, like -I
pt-print address.txt                         # positional .txt and .md files are text
rsvg-convert -h 300 icon.svg | pt-print -    # SVG and other formats via pipe
hostname | pt-print -                        # text via pipe
pt-print --copies 3 'Port 1'                 # three labels, each cut
pt-print --multi-label 'Port 1' -C 'Port 2'   # two labels in one print, cut between them
pt-print --chain 'Part 1' && pt-print --chain 'Part 2' && pt-print -C   # no feed between, then cut
pt-print -P 'Check me'                       # show the label first, print after "y"
pt-print -q 'Port 1' || echo failed          # no output except errors, for scripts
pt-print -Q https://example.ch -t example.ch  # QR code followed by text
```

All texts, images and other content of a call form one label, and all options apply to the whole label, wherever they stand: `pt-print 'A\nBBBB' -a c` centers the text. For several labels in one print, or for settings that change within a label, use [`--multi-label`](#several-labels-and-cutting---multi-label--c---copies---chain). All options: [Options](#options).

Lengths are in mm; `cm` and `px` are given as a unit: `--pad 5`, `--pad 1.5cm`, `--pad 30px`. Words as values can be abbreviated as long as they are unambiguous: `-a r` is `-a right`, `--font-size a` is `--font-size auto`. `auto` leaves the choice to the program, also if the configuration file has a value, `none` switches a limit off.

### Content: text, images, QR codes, lines

Texts, images, QR codes, padding, lines, drawings and cuts are printed in the order of the command line.

#### Line breaks

```sh
pt-print -t 'foo\nbar\nbaz'      # the program splits at the literal \n
pt-print 'foo\nbar\nbaz'         # the same as positional argument
pt-print -t $'foo\nbar\nbaz'     # bash/zsh ANSI-C quoting: real line breaks
pt-print -t foo -n bar -n baz    # single lines
```

In `$'...'` the shell evaluates backslashes itself: double Markdown escapes (`$'a\\*b'` gives `a\*b`). Inside double quotes, `!` (Markdown images) is subject to bash history expansion and `$x` (LaTeX formulas) is replaced by a shell variable; use single quotes.

#### Unicode characters and symbols (`\u`)

There are several ways to enter characters that are not on the keyboard:

| Way | Example |
|---|---|
| Directly: typed, pasted or from the character map of the system | `pt-print 'A → B'` |
| `\u` with four hexadecimal digits, or one to six in braces; works in every shell, also in `cmd.exe` (there with double quotes) | `pt-print '10 k\u03a9 \u{1F512}'` |
| By the shell (bash, zsh) | `pt-print $'10 k\u03a9'` |
| From a UTF-8 file or a pipe | `pt-print label.txt` |
| LaTeX formula, see [LaTeX formulas](#latex-formulas---latex) | `pt-print --latex '$10\,\mathrm{k}\Omega$'` |

Everything else after a backslash stays text, e.g. `C:\users`. The character of `\u` is always text, never a Markdown marker. `\u` is not replaced in files, QR codes, Markdown code and formulas. `\u{5c}u03a9` prints `\u03a9` itself.

The page [Built-in symbols](docs/symbols.md) shows about 2,300 symbols and emoji as they print, with names to search for. `--list-symbols` finds them by English words and shows the code for `\u`; with the name of a group (last column) it lists the group, without a word it shows the groups:

```sh
$ pt-print --list-symbols battery
🔋	\u{1F50B}	battery	Objects
🪫	\u{1FAAB}	low battery	Objects
```

`--list-symbols -f` lists all symbols. `-v` also shows the search words, e.g. why `water` finds the shower. The columns are separated by tabs, for `cut` or a spreadsheet.

With `-P` a picture also shows how they print: `pt-print --list-symbols battery -P`, larger with `-s 24`. `pt-print --list-symbols -f -P` shows all symbols by group in one large picture.

A selection of useful characters for labels, to copy; all of them print with the default fonts Roboto and Roboto Mono:

- **Units and mathematics:** `° µ Ω ± × ÷ ≈ ≠ ≤ ≥ ∞ √ ² ³ ½ ¼ ¾ ‰`
- **Greek:** `α β γ δ λ π φ Δ Σ Φ`
- **Punctuation and currency:** `€ £ ¥ § © ® ™ • · … – — „ “ « »`
- **Arrows:** `← ↑ → ↓ ↔ ↕ ↗ ↘ ↙ ↖ ⇄ ↻ ↺ ➜`
- **Shapes:** `▲ ▼ ◀ ▶ ● ○ ■ □ ◆ ◇ ★ ☆`
- **Check marks and boxes:** `✓ ✔ ✗ ✘ ☐ ☑ ☒`
- **Warnings and technology:** `⚠ ⚡ ☢ ☣ ☠ ⚙ ⌂ ⌀ ∿`
- **Everyday symbols and keys:** `☎ ✉ ♻ ♥ ❄ ☀ ✂ ♀ ♂ ⌘ ⌥ ⇧ ⏎`
- **Power and lock:** `⏻ ⏼ 🔒 ⏚ ⎓`
- **Emoji:** `✅ ❌ 🔋 🔌 💡 🔧 🔑 📞 🚫 🚿 🛒 🔥 💧`, and nearly all others

Characters that the chosen font lacks come from the built-in Noto fonts for symbols and emoji, in one weight only; for Roboto Mono also from Roboto, e.g. `₂ ℃ ⅓`. Emoji print in black without skin tones: `👍🏽` as `👍`. A character that is missing there too, such as most box-drawing characters (`├`) or Chinese characters, is an error, with `-f` an empty box.

`--symbol-fonts` takes these characters from other fonts, names with styles or files, separated by commas and searched in this order. Only the given fonts are used; `auto` stands for the built-in ones, so it usually comes last:

```sh
pt-print --symbol-fonts 'Segoe UI Emoji,auto' 'Battery 🔋'
pt-print --symbol-fonts 'Noto Emoji:bold,auto' --font Roboto:bold 'Battery 🔋'
```

A character that a font has only in color, such as all emoji of Noto Color Emoji, counts as missing in it. In the configuration file the key is `symbol-fonts = ["Segoe UI Emoji", "auto"]`; an array also allows file names with a comma.

#### Text from a file or a pipe (`--text-file`)

A positional argument ending in `.txt` prints the text of this UTF-8 file; one ending in `.md` (or `.markdown`, `.mdown`, `.mdwn`, `.mkd`, `.mkdn`, `.mkdown`) too, and it switches on [Markdown](#markdown--m) for the whole print, unless `--no-markdown` is given. `-` reads standard input and recognizes text or a PNG image. `--text-file <file>` takes files with any ending and never switches on Markdown; `-` is standard input there too. Each line of the file is a line of the label. A line break at the end is ignored, a tab prints as one space, and `\n` in the file stays as it is.

```sh
hostname | pt-print -
date +%F | pt-print Backup -p 2 -
pt-print address.txt
pt-print label.md                                      # with Markdown
pt-print --text-file /etc/hostname                     # any ending
rsvg-convert -h 300 icon.svg | pt-print - -p 2 name.txt
```

Standard input can be read only once per call: by `-`, `-i -`, `-I -` or `--text-file -`. Use `-t` to print a dash or a text with such an ending: `-t -`, `-t example.md`.

#### Images and QR codes (`-i`, `-I`, `-Q`)

`-i <file>` prints a PNG image in its own size, one pixel per dot; `-I <file>`, like a positional argument ending in `.png`, scales it down if it is higher than the tape. Images are converted to black and white: pixels darker than medium gray become black. `--image-threshold <percent>` (1–100, default 50, configuration key `image-threshold`) moves this limit: larger values print darker, so that a light logo does not disappear, smaller ones lighter, e.g. to drop a gray background. It also applies to images in Markdown.

`--dither` prints the gray tones of photos as a pattern of dots (Floyd–Steinberg) instead; `--no-dither` switches back, the configuration key is `dither` (`true`, `false`, `"pairs"` or `"fine"`). With it, `--image-threshold` makes the image darker or lighter, while white and black stay as they are. A photo needs wide tape to be recognizable; logos and text are sharper without `--dither`.

With `--high-resolution`, `--dither=fine` uses every dot instead of pairs of dots (`--dither=pairs`, the default). This is sharper, but tones from about 60 % black on become black, so it suits light images; a smaller `--image-threshold` makes a dark one lighter. Without `--high-resolution` both are the same.

`-Q <text>` prints a QR code as large as the tape allows; put a readable text next to it with `-t`. `--qr-ecc` (`low`, `medium`, `quartile` or `high`, default `medium`) sets the error correction of all QR codes: more correction needs more modules, so they get smaller.

The modules of a QR code are whole dots, so its size changes in steps: `--vmargin`, `--frame`, a longer text or a higher `--qr-ecc` can make it much smaller at once, `--full-width` larger. If the modules are only 1 dot (0.14 mm), `pt-print` stops with `QR code modules are only 1 px (0.14 mm), may be hard to scan`; shorten the text, use less margin or wider tape, or print it anyway with `-f`. On 3.5 and 6 mm tape this applies to every QR code. At least 1 module stays white above and below the code, counted up to the edge of the tape or the line of a frame.

```sh
pt-print -I logo.png -p 2 'Panel 3'
pt-print --image-threshold 80 -I light-logo.png
pt-print --dither -I photo.png
pt-print --dither --image-threshold 35 -I dark-photo.png     # lighter
pt-print -H --dither=fine -I light-photo.png                 # finer pattern
pt-print --qr-ecc quartile -Q https://example.ch -t example.ch
```

#### SVG, PDF, JPEG and other formats via pipe (`-I -`)

`pt-print` reads PNG only. Other formats are converted by another program and piped in: the file name `-` reads a PNG from standard input.

| Format | Command |
|---|---|
| SVG | `rsvg-convert`, `resvg`, `inkscape`, `magick` |
| PDF | `pdftocairo`, `magick` |
| JPEG, WebP, HEIC, AVIF | `magick`; `ffmpeg` for JPEG and WebP |
| Diagrams, plots | `dot` (Graphviz), Matplotlib |
| Clipboard | `wl-paste` (Wayland), `xclip` (X11) |

**ImageMagick** (`magick`; version 6: `convert`):

```sh
magick -background none -density 1200 icon.svg png:- | pt-print -I - -p 2 'Panel 3'
magick photo.jpg png:- | pt-print -I -                   # also .webp, .heic, .avif
magick logo.png -trim +repage png:- | pt-print -I -      # without the white border
magick photo.jpg -threshold 70% png:- | pt-print -I -    # more black (less: 30%)
magick photo.jpg png:- | pt-print --dither -I -          # gray as a pattern of dots
```

**librsvg, resvg, Inkscape** (SVG):

```sh
rsvg-convert -h 300 icon.svg | pt-print -I -
resvg -h 300 icon.svg -c | pt-print -I -
inkscape icon.svg -h 300 --export-type=png --export-filename=- | pt-print -I -
```

**Poppler** (PDF, first page; another one with e.g. `-f 2`):

```sh
pdftocairo -png -singlefile -r 600 label.pdf - | pt-print -I -
```

**FFmpeg**:

```sh
ffmpeg -loglevel error -i photo.webp -f image2pipe -c:v png - | pt-print -I -
```

**Graphviz**:

```sh
echo 'digraph { rankdir=LR; A -> B -> C }' | dot -Tpng -Gdpi=300 | pt-print -I -
```

**Matplotlib** (`plot.py` ends with `fig.savefig(sys.stdout.buffer, format="png", dpi=300)`):

```sh
python3 plot.py | pt-print -I -
```

**Clipboard**:

```sh
wl-paste --type image/png | pt-print -I -                    # Wayland
xclip -selection clipboard -t image/png -o | pt-print -I -   # X11
```

- Convert to more pixels than the tape is high: `-I` only scales down, a small image stays small.
- White symbols on a transparent background print as nothing; invert them with `-channel RGB -negate +channel` in `magick`.
- `-` works once per call, as the file of `-i`, `-I` or [`--text-file`](#text-from-a-file-or-a-pipe---text-file) or as an image in Markdown (`-m -t '![](-) Panel 3'`, scaled to the line height); on its own it is an image like `-I -` or text, depending on the content.
- `-P` needs a terminal and does not work with a pipe. Check the label with `--tape-width 12 -w label.png` instead.
- Windows: PowerShell before version 7.4 damages binary data in pipes. Run the pipe in `cmd` there: `cmd /c "magick photo.jpg png:- | pt-print -I -"`.
- A single path of an SVG file can be drawn without another program: [`--draw-svg-path`](#drawings---draw-svg-path).

#### Vertical lines (`--vline`)

`--vline` prints a line from the bottom to the top of the printable area, 1 px thick; `--vline=2mm` or `--vline=5px` a thicker line or a bar (the value only with `=`). Repeated lines join without a gap: `--vline --vline` is 2 px thick, `--vline -p 2px --vline` a double line. There is no space around the line, add it with `-p`. `--vmargin` shortens it. With `--high-resolution` a px is half as thick.

With auto cut the PT-P710BT loses about one raster line at one place of a longer label, so a line of 1 px exactly there can be missing; [`--compensate-cut`](#narrower-stroke-about-23-mm-after-the-cut---compensate-cut) prevents this.

#### Drawings (`--draw-svg-path`)

`--draw-svg-path <data>` draws a symbol or a small schematic from SVG path data, the attribute `d` of a `<path>` in an SVG file. The commands (`M` move, `L` line, `C` curve, `A` arc, `Z` close, …) are explained with examples in the [MDN tutorial on paths](https://developer.mozilla.org/en-US/docs/Web/SVG/Tutorials/SVG_from_scratch/Paths) and listed in the [MDN reference of `d`](https://developer.mozilla.org/en-US/docs/Web/SVG/Reference/Attribute/d). Numbers with exponents (`1e3`) are not supported. Without further options the path fills the height of the tape.

```sh test
pt-print --force-tape-width 76 -w label.png --draw-viewbox '0 0 32 24' --draw-svg-path 'M2 12H8L10 6L14 18L18 6L22 18L24 12H30' -p 2 R1   # resistor
pt-print --force-tape-width 76 -w label.png --draw-fill --draw-svg-path 'M13 0L2 14H10L7 24L20 9H12Z' -p 2 '230 V'   # filled lightning bolt
```

These options apply to all drawings, with `--multi-label` to the following ones:

- `--draw-viewbox '<min-x> <min-y> <width> <height>'` sets the area of the drawing in the coordinates of the path; its height is scaled to the tape. It can be copied from the `viewBox` of an SVG file. With the same area and stroke, several symbols have the same scale and their connections meet. A path outside the area is an error, `-f` clips it. `none` goes back to the bounding box of the path; a horizontal line has no height, so it needs an area.
- `--draw-stroke <length>` sets the thickness of the lines on the tape in mm or px (default `2px`); it is not scaled with the drawing.
- `--draw-fill` fills the path instead of drawing its lines, as most icons need it; `--no-draw-fill` switches back.

Invalid path data is an error, but numbers missing at the end of a command are not always noticed: that part is then left out. Look at the result with `-P` or `-w` first.

#### On top of each other (`--overlay`)

`--overlay` draws the next text, image, drawing or other content on top of the previous one instead of after it. The shorter one is centered on the longer one, or stands at its start or end with `-a left` or `-a right`. With `--overlay=white` it is cut out in white, e.g. a text in a filled drawing:

```sh test
pt-print --force-tape-width 76 -w label.png --font-size 24 --draw-svg-path 'M10 0H50L60 10L50 20H10L0 10Z' --overlay OFF
pt-print --force-tape-width 76 -w label.png --font-size 24 --draw-fill --draw-svg-path 'M10 0H50L60 10L50 20H10L0 10Z' --overlay=white OFF
```

- `-a` also aligns the lines of the texts. With `--multi-label` it can differ for each content, e.g. a mark at each end of a drawing.
- It applies to the next content only; repeat it to draw more on top: `A --overlay B --overlay C`.
- The automatic font size uses the whole height of the tape, as without `--overlay`; `--font-size` makes a text smaller, so that it fits into a drawing.
- `--invert` applies to the finished picture, and `--frame` surrounds it. Flag labels (`-F`) can't be combined with it.
- Nothing is checked or kept white around a QR code: test with your phone whether a code with a logo on it can still be read. `--qr-ecc high` helps.

#### Below each other (`--below`)

`--below` puts the next text, image, drawing or QR code below the previous one instead of after it, e.g. a text below an icon. All rows are equally high; `--below=<height>` sets the height of the row after it, in mm, px or percent of the height, and the others share the rest:

```sh test
pt-print --force-tape-width 76 -w label.png --draw-svg-path 'M0 0H60V40H0Z M10 10H50V30H10Z' --below Screen
pt-print --force-tape-width 128 -w label.png -Q https://example.org --below=4 example.org -p 2 'Shelf 3'
pt-print --force-tape-width 76 -w label.png --frame A --below=30% 'Row 2'
```

- It applies to the next content only; repeat it for more rows: `A --below B --below C`. Content after them stands beside them again.
- The value only with `=`: in `--below 4` the 4 is a text.
- `--row-gap <length>` sets the space between the rows (default 0.3 mm; configuration key `row-gap`). Letters rarely fill their row, so the space looks larger; `--row-gap 0` moves a text closest.
- The shorter ones are centered, `-a left` or `-a right` puts them at the start or end. Texts, `-I`, drawings and QR codes follow the height of their row; `-i` higher than its row is an error.
- `--vmargin`, `--frame` and `--invert` apply to all rows together. Not with `--overlay` for the same content, flag labels (`-F`), `-c` and `-p`.
- A QR code needs height: on 12 mm tape there is only room for a short one.

### Font, Markdown and LaTeX

#### Font (`--font`, `--code-font`)

Without `--font`, texts are set in the built-in Roboto, inline code of Markdown in the built-in Roboto Mono. `--font` chooses another font: an installed one by its name, with styles after `:`, or a font file:

```sh
pt-print --font 'DejaVu Sans:bold:italic' 'Hello'
pt-print --font ~/fonts/Label.ttf 'Hello'
```

`auto` stands for the built-in font, also with styles. It overrides a font of the configuration file:

```sh
pt-print --font auto 'Hello'
pt-print --font auto:bold 'Hello'
```

`--list-fonts` shows the available fonts, one line per family, with words only those with all of them in the name:

```sh
$ pt-print --list-fonts mono
DejaVu Sans Mono	latin,greek,cyrillic,armenian,georgian,arabic,lao,arrows,math,symbols	sans	mono	regular,bold,italic	installed
Roboto Mono	latin,greek,cyrillic	unknown	mono	regular,bold,italic	built-in
```

The columns are separated by tabs (`cut -f1` gives the names for `--font`): name; scripts and kinds of characters; group; `mono` if all characters have the same width; weights and `italic`; `built-in` if the font is not installed. The group is `handwriting`, `decorative`, `serif`, `sans`, `dingbats` (symbols and icons) or `unknown`, as the font file says it; some decorative fonts do not. `-` stands for what is not known.

A word with a colon is a filter for one of these properties; a comma means "or", all words have to apply:

```sh
pt-print --list-fonts :mono                              # fixed width
pt-print --list-fonts :handwriting,decorative,unknown    # to find a decorative font
pt-print --list-fonts noto :thai,lao :bold               # Thai or Lao, with a bold face
pt-print --list-fonts :chars=ÄÖÜß                        # fonts with all of these characters
```

Without a filter for scripts or characters the list only has fonts for Latin letters and symbols (`:latin,symbols`) and says how many others are hidden; `:all` shows them, e.g. `pt-print --list-fonts thai :all`. An unknown filter gives an error with all valid ones. The program shows whether a font has the characters of a script, not whether it sets texts in it correctly.

`-f` also lists the members of a family that have a name of their own, such as `Noto Sans Mono Black`; `-v` adds the font file.

With `-P` a picture shows the same fonts by group, each with the text of `-t` as it prints and its name, in the size of `-s` (default 11 pt). This is the quickest way to find a font for a label:

```sh
pt-print --list-fonts -P -t 'Rack 3'                     # all fonts for Latin letters
pt-print --list-fonts :handwriting,decorative,unknown -P -t 'Rack 3' -s 20
```

A font that lacks a character of the text gets a note. Without `-t` there is an example text; symbol fonts and fonts for the script of a filter show some of their own characters. If the picture gets larger than 16,000 px, use a word, a filter or a smaller `-s`.

The built-in fonts have the styles regular, `bold`, `italic` and `bold:italic`. `--font Roboto` is the installed Roboto, which can be another version and have more weights, e.g. `Roboto:light`; the built-in one stands in if it is not installed.

#### Font size (`-s`, `--font-size`)

`-s`/`--font-size` (configuration key `font-size`) takes points with up to two decimal places, with `.` or `,`, from 0.01 to 144; `auto` (the default) or `0` chooses the size automatically. The automatic size is searched in whole points as in `ptouch-print`, then to a tenth of a point, so it is never smaller than there and less than 1 pt larger.

At 180 dpi one point is 2.5 dots. Many TrueType fonts are scaled to whole dots, so their text only changes in steps of about 0.4 pt: `8.25` and `8.5` look the same, `8`, `8.5` and `9` differ.

```sh
pt-print -s 8.5 -t 'between 8 and 9 pt'
```

#### Text weight (`--text-threshold`)

Text is rasterized like `ptouch-print` (libgd with FreeType), so labels have the same weight. `--text-threshold <percent>` (configuration key `text-threshold`) sets the coverage from which a dot of text is black, 1–100; smaller values print heavier, larger ones thinner. It applies to all text, including Markdown and `--code-font`, not to images and QR codes.

| Resolution | Default | Coverage (0–255) |
|---|---|---|
| normal | 44 % (as `ptouch-print`) | 112 |
| `-H`/`--high-resolution` | 36 % (keeps the weight of the normal resolution) | 92 |

Only the default depends on the resolution: a value given with `--text-threshold` or in the configuration file applies unchanged in both resolutions.

```sh
pt-print --text-threshold 30 -t 'heavier'
pt-print -H --text-threshold 44 -t 'high resolution, threshold as in normal resolution'
```

#### Ligatures (`--ligatures`)

Texts get the standard ligatures of the font, e.g. `fi` and `fl` in Roboto. `--ligatures all` (configuration key `ligatures`) adds its optional ones, in Roboto `ff` and `st`; `--ligatures standard` is the default. It also applies to Markdown and inline code, not to `--vertical` and formulas. A font without optional ligatures prints the same with both.

```sh test
pt-print --force-tape-width 76 -w label.png --ligatures all 'Stoff'
```

A zero-width non-joiner between two letters prevents a single ligature: `$'f\u200ci'` in bash.

#### Text from right to left (`--direction`)

Farsi, Arabic and Hebrew print from right to left with joined letters, also mixed with Latin text and numbers, wrapped (`-W`), rotated (`-r`) and on flag labels (`-F`). The built-in fonts have no Arabic or Hebrew letters, so choose an installed font:

```sh
pt-print --font Vazirmatn 'پرینتر HP'
pt-print --symbol-fonts 'Noto Sans Arabic,auto' 'پرینتر HP'   # Latin letters in Roboto
```

A font without Latin letters such as Noto Sans Arabic belongs in `--symbol-fonts`, as Latin letters and ASCII digits always come from `--font`.

- Every line has the direction of its first letter; a line without letters such as `021 5555` stays as it is. `--direction rtl` or `ltr` (configuration key `direction`) sets it for all lines, e.g. for a Farsi line that starts with a Latin word.
- Without `-a`, a text whose first letter is one from right to left is aligned right.
- Within a line from right to left, groups of digits change their order, as in other programs: `021 5555` after a Farsi word prints as `5555 021`, also with a hyphen. A left-to-right mark before the number keeps them: `'تلفن \u200e021 5555'`.
- Not with `-m` and formulas (`--latex`); with `--vertical`, Arabic letters are an error, as they would not be joined.
- Hebrew vowel points may be misplaced, depending on the font (always a warning; right e.g. in Noto Sans Hebrew), and fonts in the Nastaliq style are not tested.

#### Markdown (`-m`)

With `-m` every line of a text block is inline Markdown; formatting never spans lines.

| Syntax | Result |
|---|---|
| `**bold**`, `__bold__` | bold (`<font>:bold`) |
| `*italic*`, `_italic_` | italic (`<font>:italic`) |
| `++underline++` | underlined |
| `~~strike~~` | struck through |
| `` `code` `` | set in `--code-font` (default `Roboto Mono`) |
| `![alt](logo.png)` | PNG image, scaled to the line height; local paths only, also as file URL (`file:///tmp/my%20logo.png`) |
| `---` (own line, between two text lines) | horizontal rule |
| `\*` | a literal `*` (any ASCII punctuation) |

Everything else is text: block syntax (`# x`, `1. x`, `- x`, `> x`), links, HTML and entities (`&amp;`). Styles combine: `***x***`, `~~**x**~~`. Markers work only at word boundaries: `snake_case`, `C++` and `5*3*2` stay text, `**bold**.` and `«**x**»` are formatted.

```sh
pt-print -m -t '**Kabel** `L1`' -n '---' -n '++230 V++ ~~400 V~~'
pt-print -m -t '![logo](logo.png) Firma'   # single quotes: no history expansion of '!'
```

#### LaTeX formulas (`--latex`)

With `--latex` a formula stands between two `$` in a text, also together with `-m`. Use single quotes, otherwise the shell replaces `$x`.

```sh
pt-print --latex -t 'Wert $R_{ges} = 10\,\mathrm{k}\Omega \pm 5\,\%$'
pt-print --latex -t '$\sqrt{x^2 + y^2}$' -p 2 -t '$\frac{1}{2}$'   # blocks of their own size
pt-print -m --latex -t '**Summe** $\sum_{i=1}^{n} x_i$\n$\nu \neq 0$'
```

- Supported: superscript and subscript, Greek letters, `\frac`, `\sqrt`, `\sum`, `\prod`, `\int`, `\left`/`\right`, relations and arrows (`\pm`, `\cdot`, `\times`, `\leq`, `\geq`, `\neq`, `\approx`, `\infty`, `\to`), `\mathrm`, `\mathbf`, `\text`, `\vec`, spaces (`\,`, `\quad`) and `pmatrix`. Other commands may work. There are no colors and no `\ce`; write `$\mathrm{H_2SO_4}$`.
- `5 $ and 6 $` stays text: the opening `$` is followed by a non-space, the closing one follows a non-space and has no digit after it. `\$` is always the character `$`.
- `\n` inside a formula does not start a new line, so `\nu` and `\neq` work.
- Text and formulas of a block have the same size. A high formula such as a fraction makes the whole block smaller; put it into a block of its own (`-t`) to keep the text large.
- Formulas are set in the built-in KaTeX fonts; characters missing there come from `--font`. An invalid formula is an error and nothing is printed.
- `--no-latex` switches it off; configuration key `latex`. Not with `-W` and `--vertical`.

### Lines and length

#### Line placement (`--line-distribution`, `--valign`, `--line-spacing`, `--line-gap`, `--vbox`, `--tight-lines`)

These options set where the lines of a text block go across the tape. Like `-a`, each applies to all texts, with `--multi-label` to the texts after it, up to its next occurrence; the configuration keys of the same names apply without the option, or before it.

| `--line-distribution` | Free space |
|---|---|
| `around` (default, as `ptouch-print`) | margins of half a gap |
| `evenly` | margins as large as the gaps |
| `between` | no margins, all space between the lines |
| `stack` | lines at the line spacing of the font, the block centered |

`--valign top` or `bottom` sets the lines as a compact block at that edge and takes priority over `--line-distribution`: `stack` and `around` then only set how close the lines stand, `evenly` and `between` are ignored with a warning. `--valign center` (the default) returns to `--line-distribution`.

`--line-spacing <factor>` (0.5–5) times the line spacing of the font, plus `--line-gap <length>` (mm or px, 0–20 mm), is the distance from line to line; the automatic font size makes the lines fit with it. `auto` returns either option to not set. Below 1 lines may come close; dots side by side are fine, but if a dot is printed by two lines, `pt-print` stops with `lines 1 and 2 overlap`.

`--tight-lines` sets the lines closer: the descenders of a line may reach down to the top of the capitals of the next line, so the automatic font size gets larger (most with several lines on wide tapes). If a dot would be printed by two lines, for example by an accent under a descender, the size is reduced; with `--font-size` `pt-print` stops with `lines 1 and 2 overlap`. It cannot be combined with `--line-spacing` or `--line-gap`; `--no-tight-lines` switches it off for the following texts.

`--vbox` sets what a line measures for the font size and the position:

| `--vbox` | Line box |
|---|---|
| `ink` (default, as `ptouch-print`) | the printed dots of each line; texts next to each other have different baselines (`HHH` higher than `ggg`) |
| `measure` | the measuring text of the automatic font size (all characters of the line plus all ASCII characters): the same baseline for all texts of the same size; characters beyond them, such as `Ä` or `É`, make the box taller unless they are given with `--measure-extra` |
| `font` | ascender to descender of the font file |
| `cap` | the capitals: larger text, descenders and accents reach beyond the box; the size is reduced until they stay on the tape and no dot is printed by two lines or by a line and a Markdown rule (dots may touch) |

```sh
pt-print --vbox measure HHH -t aaa -t ggg
pt-print --vbox measure --measure-extra ÄÖÜ Apfel -t Äpfel
pt-print --vbox cap 'ROOM 12'
pt-print --line-distribution stack --valign top 'Rack 3\nHE 12'
pt-print --line-gap 1mm 'Port 1\nPort 2'
pt-print --tight-lines 'Rack 3\nHE 12\nPatch'
```

#### Length and font size limits (`--max-length`, `--fixed-length`, `--max-font-size`, `--min-font-size`)

`--max-length <length>` (mm or px, 1–1000 mm) limits the length of each text block: the automatic font size gets smaller until the block fits. If it does not fit even at the smallest size, or with `--font-size`, `pt-print` stops with `text '…' is longer than --max-length: …`; with `-f` the text is cut (at its end, with `-a right` at its start, with `-a center` on both sides). Images, QR codes and marks are not limited.

`--fixed-length <length>` makes each text block exactly that long: the font size is limited as with `--max-length`, then the block is padded with white, placed by `-a` (left at the start, `center` in the middle, `right` at the end). It cannot be combined with `--max-length` for the same block.

`--max-font-size` and `--min-font-size` (default 4) limit the automatic font size; the search starts at `--min-font-size` and goes up in whole points, then in tenths. Like `-a`, all of them apply to the texts after them; `--max-length none`, `--fixed-length none` and `--max-font-size none` remove the limit (configuration keys `max-length`, `fixed-length`, `max-font-size`, `min-font-size`).

```sh
pt-print --max-length 30 'Rack 3 Port 12'
pt-print --multi-label --max-font-size 12 Server --max-font-size none 'Rack 3'
pt-print --min-font-size 6 --max-length 20mm 'Port 1\nPort 2'
pt-print -a center --fixed-length 25 'Port 1' -c 'Port 2' -c 'Port 10'
```

#### Word wrap (`-W`)

`-W`/`--wrap` wraps the lines of the text blocks at spaces so that each fits `--max-length` or `--fixed-length` (one of them is needed) as large as possible. `pt-print` tries every number of lines and takes the one with the largest font size; the lines are balanced (`Server Rack` / `Room 3` rather than `Server Rack Room` / `3`). Lines given with `-n` or `\n` stay apart. A word that is longer than the length even at the smallest size is an error (`-f` cuts it). `--no-wrap` switches it off; configuration key `wrap`. Not with `-m`.

```sh
pt-print -W --max-length 30 'Server Rack Room 3'
pt-print -W -a center --fixed-length 25 'Patch Panel Port 12 Floor 2'
```

### Rotated, vertical and flag labels

#### Rotated text (`-r`, `--rotate-repeat`)

`-r`/`--rotate` turns the text blocks by `--angle` (90, the default, 180, 270 or -90, counterclockwise). With 90 and 270 the block is laid out unrotated as large as the tape width allows (the lines run across the tape, `-a` and the vertical options act before turning); the label is as long as the block, with `--max-length` at most that long, with `--fixed-length` exactly that long (`--valign` places the lines along it). `--rotate-repeat` repeats the turned block along `--max-length` or `--fixed-length` (one of them is needed): the copies continue the line spacing, the last one is cut. 180 turns a normal text block upside down. `--no-rotate`, `--no-rotate-repeat` switch them off; configuration keys `rotate`, `rotate-repeat`, `angle`. Works with `-m`, not with `-W`.

```sh
pt-print --multi-label -r 'Rack 3' -c --no-rotate 'Port 12'
pt-print --rotate-repeat --max-length 60 'CAT6'
pt-print -r --angle 270 --fixed-length 20 --valign top 'A1\nB2'
```

#### Vertical text (`--vertical`)

`--vertical` sets the text blocks with upright letters one below the other along the tape; every line (`-n`, `\n`) is a column, the first one on the left when you hold the label upright.

- **Letters:** `--line-spacing`, `--line-gap`, `--tight-lines`, `--vbox` and `--line-distribution` act on the distance from letter to letter. With `--fixed-length`, `--line-distribution between` or `evenly` spreads the letters over the whole length.
- **Columns:** `--column-gap <length>` (mm or px, 0–20 mm) is the space between the columns, `auto` (the default) is half the font size.
- **Position:** `-a` places shorter columns, and the block with `--fixed-length`, along the label: `left` at the start of the text, `center`, `right` at its end. `--valign` places the columns across the tape.
- **Size:** without a length the letters get as large as the tape width allows, so a single column makes a long label; limit it with `--max-length`, `--max-font-size` or `--font-size`.

`--angle 270` starts the text at the end of the label. `--no-vertical` switches it off; configuration keys `vertical`, `column-gap`. Not with `-r`, `--rotate-repeat`, `-W`, `-F` and `-m` (`--no-markdown` if it is set in the configuration file).

```sh
pt-print --vertical --font-size 9 --line-spacing 1.2 Vertikal -n 01234567890
pt-print --vertical --max-length 40 --column-gap 2 'Rack\nA12'
pt-print --vertical --fixed-length 60 --line-distribution between -a center 'SERVER\nEG'
```

#### Flag labels for cables (`-F`)

`-F`/`--flag` prints the text blocks as flag labels: the label is `--max-length` or `--fixed-length` long (one of them is needed), the text stands in each half, the middle wraps around the cable. The wrap area is π · `--cable-diameter` (without it a tenth of the length); fold marks (0.3 mm, `--no-fold-marks` switches them off) mark the inner ends of the halves. `-a left` (the default) puts both copies at the outer ends, `right` next to the wrap area. With `-r` the copies are turned towards the middle and placed by `--valign` (`bottom` = outer ends). A copy longer than its half is an error (`-f` cuts it). `--no-flag` switches it off; configuration keys `flag`, `cable-diameter`, `fold-marks`. Not with `--rotate-repeat` or `--angle`.

```sh
pt-print -F --max-length 60 --cable-diameter 5 'Server 3'
pt-print -F -r --fixed-length 50 'Rack 3\nPort 12'
```

### Margins and appearance

#### Margins (`--vmargin`, `--margin`)

`--vmargin <length>` (configuration key `vmargin`) keeps texts, images (`-I` is scaled to the space left) and QR codes away from the top and bottom edge of the tape; the cut mark and the middle mark keep the whole width. The margin counts from the edge of the tape, with and without `--full-width`. Without `--full-width` a strip at each edge stays white anyway (0.6 mm on 12 mm tape, 3 mm on 24 mm tape); it is part of the margin. A smaller value other than 0 (the default) is an error, with `-f` a warning; use `--full-width` for it, except on 24 mm tape, where the print head of 180 dpi printers is narrower than the tape. The configuration key gives no message, as it applies to all tapes. With heat shrink tube, 21 mm tape and `-L` the margin counts from the print area. Like `-a` it applies from its position on. It replaces `--font-margin`, which only made the automatic font size smaller and is removed.

`--margin <length>` sets the margin before and after the label when printing. Both options take one value for both ends or two values `<first>:<second>` (top and bottom, before and after), each in mm, cm or px. `--margin auto` returns to the default of the printer, if the configuration file sets a margin. With `-w` the margins are white columns in the PNG.

```sh
pt-print --vmargin 1 'Rack 3'
pt-print --vmargin 0:2mm HHH -t ggg
pt-print --margin 3mm:10mm 'Port 1'
```

#### White on black (`--invert`)

`--invert` (configuration key `invert`) prints texts, images, padding and lines white on black, with `--multi-label` up to `--no-invert`. Add space around the text with `-p`, it is black too; `--vline` is a white line there. QR codes and cut marks stay black on white.

```sh test
pt-print --force-tape-width 76 -w label.png --multi-label --invert -p 2 230V -p 2 --no-invert -p 2 'Panel 3'
```

The edges of the tape (on 12 mm tape 0.6 mm each) and the margins before and after the label stay white; `--full-width` prints up to the edges.

#### Frames (`--frame`)

`--frame` prints one frame around all texts, images and other content; with `--multi-label` it starts at its position and ends at `--no-frame`. The value, only with `=`, selects the style:

| Style | Frame |
|---|---|
| `square` | one line, the default |
| `round` | one line with rounded corners |
| `double` | two lines |
| `dashed` | a dashed line |
| `lines` | only a line at the top and at the bottom |
| `thick-thin` | a thick line outside, a thin one inside |
| `thin-thick` | a thin line outside, a thick one inside |
| `thick-thin-round`, `thin-thick-round` | the same with rounded corners |

```sh test
pt-print --force-tape-width 76 -w label.png --frame=round Cellar
pt-print --force-tape-width 76 -w label.png --multi-label --frame=double --frame-stroke 3px Cellar -p 2 -Q https://example.org --no-frame -p 2 'Shelf 3'
pt-print --force-tape-width 76 -w label.png --frame=thick-thin-round 'Happy Birthday'
```

With `lines`, a symbol before and after the frame gives a label with a symbol at each end:

```sh test
pt-print --force-tape-width 76 -w label.png --multi-label --draw-fill --draw-svg-path 'M13 0L2 14H10L7 24L20 9H12Z' --frame=lines -p 1 '230 V' -p 1 --no-frame --draw-svg-path 'M13 0L2 14H10L7 24L20 9H12Z'
```

- `--frame-stroke <length>` sets the thickness of the lines in mm or px (default `2px`), with a thick and a thin line that of the thin one; the thick one is twice as thick. The configuration key `frame` sets a style for every label, `true` is `"square"`, `false` no frame (as `--no-frame`).
- The text gets smaller, because the lines and 4 px of space need room. On 3.5 mm tape only 12 of 24 px remain. A thick and a thin line need the most room, on 12 mm tape 52 of 76 px remain, on 3.5 mm tape nothing; `--frame-stroke 1px` makes them narrower.
- `--frame -p 40` is an empty frame to write in.
- With `-F` each half of the flag label has its own frame, with `-C` each label.
- `--vmargin` before the first content moves the frame away from the edges of the tape. With `--full-width` the frame is at the very edge, where a line can be partly missing, because the tape does not always run exactly centered.

#### Up to the edges of the tape (`--full-width`)

Without this option a label ends a little before the edges of the tape, e.g. at 76 of 84 dots on 12 mm tape. `--full-width` (configuration key `full-width`) uses the whole width for text, images, QR codes, lines and black areas; the automatic font size gets larger.

```sh test
pt-print --force-tape-width 76 -w label.png --multi-label --full-width --vmargin 0.5 'Panel 3' --vmargin 0 -p 1 --vline
```

- Lines and the black ground of `--invert` are printed 2 dots beyond the edges, because the tape does not always run exactly centered. The preview and the PNG show the label without them.
- Text, images and QR codes end at the edge and may be cut off a little there; `--vmargin` keeps them away from it.
- On laminated tape a strip of about 0.3 mm can stay white at one edge (seen on 12 mm tape), probably because the printed film and the white tape below it do not lie exactly on top of each other.
- On 24 mm tape nothing changes: the print head is only 18 mm high.
- This prints beyond the print area that Brother specifies. Dots beside the tape may soil the print head or the platen roller in the long run. 9 and 18 mm tape are not tested.
- It needs a printer with a Brother raster reference (e.g. PT-P710BT, PT-P700, PT-P900) and a tape, no heat shrink tube; otherwise a warning. Not with `-L`.

#### Forcing output (`-f`)

An image (`-i`) higher than the tape, a text block higher than the tape (with `--font-size`), overlapping lines, a Markdown rule over a line, a drawing outside `--draw-viewbox`, a `--vmargin` smaller than the strip that is not printed a QR code with modules of 1 dot and a character that neither the font nor the built-in fonts for symbols and emoji have (e.g. Chinese characters) are errors. `-f`/`--force` turns them into warnings and prints anyway: images are cut evenly at the top and bottom, text is placed by `--valign` and cut, a missing character is an empty box. `-f` does not change the automatic font size and has no configuration key. `--force` is `-f`; `--force-tape-width` needs at least `--force-`.

```sh
pt-print -f --font-size 30 'Hg\nHg'
```

### Several labels and cutting (`--multi-label`, `-C`, `--copies`, `--chain`)

Every print starts with about 20–30 mm of blank tape (the distance between cutter and print head). Put several labels into one print instead of printing them one by one: with `--multi-label` (configuration key `multi-label`) `-C` between them cuts the tape there, and each part is a label of its own. `--pad` and cut marks (`-c`) leave them on one strip to cut by hand; `--copies` repeats the same label.

With `--multi-label`, settings such as `-a`, `--font`, `--font-size`, `--invert`, `--frame` or `--max-length` apply from their position on, up to their next occurrence. This is also the way to change them within a label, e.g. a frame around only a part of it:

```sh
pt-print --multi-label 'Port 1' -C 'Port 2' -C 'Port 3'
pt-print --multi-label --invert -p 2 230V -p 2 --no-invert -p 2 'Panel 3'
pt-print --multi-label --font Roboto:bold 'Router' -p 2 --font 'Roboto Mono' -s 9 '10.0.0.1'
pt-print --multi-label -t Router -s 8 -n 'Rack 3, 10.0.0.1'
```

`--font`, `--code-font`, `--symbol-fonts` and `--font-size` also work between the lines of one text: before `-n` they apply from this line on. Lines with a size keep it, the others get as large as the remaining height allows; `-s auto` returns to that. Other settings cannot stand between a text and its `-n`.

Without `--multi-label` there is one label. The same setting with different values stops with `--align is given with different values, use --multi-label`, a `-C` between texts or other content with `--cut between print commands needs --multi-label`. `-C` before or after the label is allowed.

#### Series of numbers (`--sequence`)

`--sequence <from>:<to>` prints one label per number, with a cut between them. The number replaces `{n}` in texts, text files, QR codes and paths of images:

```sh
pt-print --sequence 1:24 'Port {n}'
pt-print --sequence 01:24 'Port {n}'                          # 01, 02 … 24
pt-print --sequence 100:500:100 'Box {n}' -Q 'https://example.com/box/{n}'
```

- `24:1` counts down; a third number is the step.
- An automatic font size is the same on all labels: the smallest one that a label needs.
- `{{` and `}}` print braces. In formulas (`--latex`) and in `\u{…}` nothing is replaced. Without `--sequence`, braces are ordinary text.
- `--copies 2` prints the whole series twice. With `--multi-label`, a number can have several labels: `--multi-label --sequence 1:3 'Port {n}' -C 'Cable {n}'`.
- `-P` shows the first 5 labels, `-w label.png` writes `label-1.png`, `label-2.png` ….
- If the series stops with an error, e.g. because the tape is used up, a message says where: `stopped at {n} = 17 (17 of 24)`. Print the rest with `--sequence 17:24`. Label 16 can still be in the printer, printed but not cut: it comes out with the next label, perhaps together with a first print of label 17. If only one label is left, add `--auto-cut`, otherwise the new label is not cut off from them.
- With `-v` a line after every label shows how far the series is: `printed {n} = 16 (16 of 24)`; `sent` instead of `printed` for printers that the program does not wait for. With `--copies` alone: `printed copy 2 of 3`, and with `--cut-every` for a strip printed at once `printed copies 1-2 of 4`.
- More than 1000 numbers need `-f`.

This example is run by the tests:

```sh test
pt-print --tape-width 12 --sequence 08:10 'Port {n}' -w port.png
```

#### Labels from a table (`--data`)

`--data <file>` prints one label per row of a table, with a cut between them. The file contains tab-separated values (TSV); its first line names the columns, and `{name}` stands for the value of a column, in the same places as `{n}` of `--sequence`. For a table `devices.tsv`:

```text
name	ip	url
web	10.0.0.1	https://web.example.com
db	10.0.0.2	https://db.example.com
```

```sh
pt-print --data devices.tsv '{name}\n{ip}' -Q '{url}'
wl-paste | pt-print --data - '{name}'                         # cells copied in a spreadsheet
```

- LibreOffice exports TSV as "Text CSV" with `{Tab}` as field delimiter and without string delimiter; copied cells are tab-separated too.
- Values print as they are: `*`, `$`, `\n` or braces in a cell have no meaning, also with `-m` and `--latex`. An empty cell is an empty text.
- The names of the columns can be any text without braces; upper and lower case matter. Empty lines are skipped, every row needs as many cells as there are columns.
- Font size, copies, preview, files of `-w` and the limit of 1000 are those of `--sequence`, which cannot be combined with `--data`.
- If printing stops with an error, a message names the line of the file: `stopped at line 5 (4 of 10)`. Print the rest with `(head -n 1 devices.tsv; tail -n +5 devices.tsv) | pt-print --data - …`; what the series of numbers says about the label before it applies here too.

#### Narrower stroke about 23 mm after the cut (`--compensate-cut`)

With automatic cutting (`--auto-cut`, `--copies`, `-C`) one vertical stroke of a longer label can come out thinner than the others, or a thin line can be missing, always about 22.7 mm after the left edge of the label. The image is correct; the printer causes it: there its cutter reaches the start of the label, so it stops printing, cuts off the blank tape or the previous label, and goes on about one dot short. This was measured on the PT-P710BT and happens there with `ptouch-print` and Brother's Design&Print too.

- `--compensate-cut` (configuration key `compensate-cut`) sends the raster line at this place twice, so the stroke keeps its width. The printer does not always lose the same amount (0.4–1.3 dots), so a small difference can remain. It works on the PT-P710BT, the only model measured; other models get a warning and print as without it. It is off by default and has no effect without automatic cutting or on labels that end before that place.
- Without automatic cutting (a single label without `--auto-cut`, or `--no-auto-cut` if it is set in the configuration file) nothing is cut while printing and nothing is lost, but the blank tape before the label stays attached.
- `--margin` moves the place within the label: the distance from the cut stays the same.

```sh
pt-print --auto-cut --compensate-cut -t 'Patch panel 0000000000'
```

#### Only on the right tape (`--require-tape`)

`--require-tape <mm>` (3.5, 6, 9, 12, 18, 21, 24 or 36) prints only if a tape of this width is in the printer, which helps in scripts:

```sh
pt-print --require-tape 12 'Rack 3'
```

With another tape it stops before the preview and before any tape is used, with exit code 1, also with `-f`: `wrong tape: 24 mm in the printer, 12 mm required`. Heat shrink tube is never the right tape. With `-w` it checks the tape as well if the width comes from the printer; it does not work with `-L`, `--tape-width` and `--force-tape-width`.

### PNG, preview and `lp` (`-w`, `-P`, `-L`)

Without a printer: write a PNG for a 12 mm tape (`--tape-width 12`) and look at it, or send the label to a CUPS printer with `lp`, e.g. to check a layout on paper. These examples are run by the tests:

```sh test
pt-print --list-supported
pt-print --list-supported -v
pt-print --tape-width 12 -w label.png Hallo -c Welt
pt-print --tape-width 12 -w label.png -t 'foo\nbar'     # the program splits at the literal \n
pt-print --tape-width 12 -w label.png -t foo -n bar      # single lines
pt-print --tape-width 12 -w label.png -- -5V             # text starting with '-'
pt-print --tape-width 12 -w label.png -i logo.png -p 4 -c -p 4 -i logo.png
pt-print --tape-width 12 -w label.png A -p 1 --vline -p 1 B --vline=2mm   # line of 1 px, bar of 2 mm
pt-print --tape-width 12 -w label.png -m -t '**Kabel** `L1`' -n '---' -n '++230 V++ ~~400 V~~'
pt-print -L 'Layout test'
pt-print -L --lp-options '-d Label_Printer -o fit-to-page' --lp-width-px 300 --copies 2 'Layout test'
```

`--tape-width <mm>` (3.5, 6, 9, 12, 18, 21, 24 or 36) makes the label as if this tape were inserted in a PT-P710BT, or in the printer of `--model` (also from the configuration file). 36 mm needs a model with a wider print head, e.g. `--model PT-P900`. `--force-tape-width <px>` (1–1000) sets the width in pixels at 180 dpi instead. With both, the transport of the configuration file has no effect. `--margin` adds white columns before and after the label to the PNG; the `margin` of the configuration file does not, it only applies to printing and to the preview. When you print such a PNG, the printer adds its own margins.

`-L` renders with `--lp-width-px` (1–2400, default 203) as tape width at `--lp-dpi` (1–2400, default 203), turns the image by 90° clockwise (label start first) and runs `lp [--lp-options] [-n copies] <file>`. The output of `lp` (e.g. `request id is …`) is shown unchanged.

`-P` shows the label in the desktop's image viewer (`xdg-open`) and asks `Print this image? [Y|n]`; Enter or `y` prints, any other answer stops with "aborted" (exit code 1). It needs an interactive terminal and a graphical session; over SSH use `-w` and look at the PNG instead. `-w` and `-P` show the label as it lies on the tape, unrotated.

The preview shows the piece of tape from cut to cut, in original size (one pixel per printed dot across the tape) and below it magnified, with scales in cm:

![Preview of a label with a frame and margins on 12 mm tape](tests/golden/preview/fr-prv-01-margins.png)

- blue: the margins before and after the label (`--margin`, otherwise those of the printer)
- orange: the strip at the edge of the tape that is not printed (see `--full-width`)
- green: the rest of `--vmargin`
- hatched: blank tape, at the start without `--auto-cut` (known for the PT-P710BT) or after a label shorter than the minimum

A line across the tape is a cut of `-C`; a dashed end means that `--chain` does not cut there. With one label the scale at the top starts at the printed image, with several at each cut. The header names the tape, the resolution and how many pixels 1 mm has. The preview also shows:

- the colors of text and tape, if the printer reports them
- `tape used`: the whole print job with margins, blank tape and all copies. On the PT-P710BT this includes about 22 mm of blank tape at the start, which `--auto-cut` cuts off
- a bracket above each text with the font size used, and above each QR code with the size of its modules (dots)
- red: what `-f` cut off, also as marks at the edge of the label
- violet arrows: where the PT-P710BT loses about one raster line with automatic cutting, see [`--compensate-cut`](#narrower-stroke-about-23-mm-after-the-cut---compensate-cut)

![Preview of three copies with the tape used and the font sizes](tests/golden/preview/fr-prv-01-copies.png)

With `--tape-width` or `--force-tape-width` and without `-w`, `-P` only shows the label, no printer or terminal needed. `pt-print` ends at once; the temporary image stays for the viewer until a later preview deletes it after a day:

```sh
pt-print -P --tape-width 12 --margin 5 'Check me'
```

## Configuration

Defaults for the global options can be stored in a configuration file:

| Platform | File |
|---|---|
| Linux | `$XDG_CONFIG_HOME/pt-print/config.toml` (default `~/.config/pt-print/config.toml`) |
| Windows | `%APPDATA%\pt-print\config.toml` |
| macOS | `~/Library/Application Support/pt-print/config.toml` |

A missing file is ignored; `--config <file>` reads another file, `--no-config` none. With `--debug`, `pt-print` names the file it reads; `pt-print --version -v` shows the path of the default file.

`pt-print --show-config` shows the values that apply, from the file and from the options given with it, as TOML with where each value comes from, and prints nothing; `-v` adds every other key with its default. The output can be copied into the file:

```
$ pt-print --show-config -a center --copies 2
# config file '/home/me/.config/pt-print/config.toml'
font = "Roboto:bold"  # config file
align = "center"  # command line
copies = 2  # command line
```

The keys are the long option names without `--`: `font`, `code-font`, `symbol-fonts`, `ligatures`, `direction`, `font-size`, `text-threshold`, `image-threshold`, `dither`, `vmargin`, `row-gap`, `invert`, `frame`, `align`, `valign`, `line-distribution`, `line-spacing`, `line-gap`, `vbox`, `tight-lines`, `max-length`, `fixed-length`, `wrap`, `rotate`, `rotate-repeat`, `angle`, `vertical`, `column-gap`, `flag`, `cable-diameter`, `fold-marks`, `max-font-size`, `min-font-size`, `measure-extra`, `qr-ecc`, `copies`, `timeout`, `markdown`, `latex`, `middlemark`, `chain`, `auto-cut`, `cut-every`, `halfcut`, `high-resolution`, `compress`, `mirror`, `full-width`, `compensate-cut`, `multi-label`, `preview`, `debug`, `quiet`, `transport` (`"usb"`, `"bluetooth"` or `"lp"`), `bt-address`, `bt-channel`, `bt-port`, `usb-serial`, `margin`, `model`, `lp-dpi`, `lp-width-px` and `lp-options`. Keys of options a platform does not have (`bt-address` and `bt-channel` on Windows and macOS, `bt-port` on Linux, `lp-*` and `transport = "lp"` on Windows) are ignored there, so one file can serve several platforms. Print commands (`-t`, `-i`, …), `--cut`, `--info`, `-w` and `--force-tape-width` are not allowed. Words are written in full here. Unknown keys and invalid values stop with an error naming the key.

The command line wins over the file. A switch that the file turns on is turned off with `--no-<switch>`, e.g. `--no-markdown`, or with its short option, e.g. `--no-m` or `--no-8` for `--no-chain` (upper and lower case differ: `--no-M` is `--no-middlemark`); `-U`, `-B` or `-L` replace `transport`. A commented example with all keys is [`docs/config.example.toml`](docs/config.example.toml); for a Bluetooth printer:

```toml
font = "Roboto:bold"
align = "center"
transport = "bluetooth"
bt-address = "EC:79:49:00:11:22"
bt-channel = 2
```

## Options

The options of all platforms; an option that exists only on some platforms names them. `pt-print --help` shows the options of the platform it runs on; an option of another platform stops with `Option --<option> is not supported on this platform`. `-B` selects the Bluetooth printer: `--bt-address` on Linux, `--bt-port` on Windows and macOS.

<!-- generated from the options of all platforms -->

**Content (printed in the order given)**

| Option | Description |
|---|---|
| `-t, --text <text>` | Print line of \<text\>. If the text contains spaces, use quotation marks around it. \\n will be replaced by a newline, \\u03a9 or \\u{3a9} by this Unicode character |
| `[TEXT]...` | Text, like --text at the same position; a file ending in .png is an image, like --image-scaled, one ending in .txt a text, like --text-file, one ending in .md too, with --markdown; - reads a text or a png image from stdin |
| `--text-file <file>` | Print the text of a UTF-8 file, line by line, like --text; \\n stays as it is; - reads it from stdin |
| `-n, --newline <text>` | Add text in a new line. \\n and \\u are replaced as in --text |
| `-i, --image <file>` | Print the given png image (converted to black/white); - reads it from stdin |
| `-I, --image-scaled <file>` | Print the given png image (converted to black/white), scaled down if higher than the tape width; - reads it from stdin |
| `--image-threshold <percent>` | Luminance in percent below which a dot of an image is black, 1-100 (default 50); larger is darker |
| `--dither[=<pattern>]` | Print the gray tones of images as a pattern of dots, e.g. for photos; with --high-resolution of pairs of dots: pairs (default), or of every dot: fine, sharper, but dark tones become black |
| `--no-dither` | Switch off --dither |
| `-Q, --qrcode <text>` | Print \<text\> as a QR code across the tape |
| `-p, --pad <length>` | Add blank tape: mm (default, e.g. 5 or 2.5), cm or px (e.g. 30px); 0.1-100 mm or 1-1000 px |
| `--vline[=<length>]` | Print a vertical line over the width of the tape, 1 px thick or \<length\>: mm (default), cm or px, 0.1-100 mm or 1-1000 px; repeat it for a thicker line |
| `--draw-svg-path <data>` | Draw SVG path data, the attribute d of an SVG path, e.g. 'M0 0L9 9H30', as high as the tape or as --draw-viewbox says |
| `--draw-viewbox <min-x min-y width height>` | Area of the drawings in the coordinates of their path, scaled to the height of the tape, as viewBox in SVG, e.g. '0 0 32 24'; none: the bounding box of the path (default) |
| `--draw-stroke <length>` | Thickness of the lines of the drawings on the tape: mm (default), cm or px, 0.1-10 mm or 1-100 px (default 2px) |
| `--draw-fill` | Fill the drawings instead of drawing their lines, e.g. for icons |
| `--no-draw-fill` | Switch off --draw-fill |
| `--overlay[=<color>]` | Draw the next text, image or other content on top of the previous one instead of after it, the shorter one centered or placed by --align: black (default), or white to cut it out |
| `--below[=<height>]` | Put the next text, image or other content below the previous one instead of after it, e.g. a text below an icon, the shorter one centered or placed by --align; \<height\> of its row: mm (default), cm or px, 0.1-100 mm or 1-1417 px, or 1%-99% (default: equal rows) |
| `--row-gap <length>` | Space between the contents of --below: mm (default), cm or px, 0-20 mm or 0-300 px (default 0.3) |
| `-c, --cutmark` | Print a mark where the tape should be cut |
| `-C, --cut` | Cut the tape here; without anything to print: cut immediately; between texts and other content only with --multi-label |
| `--multi-label` | Print several labels, cut between them with --cut; settings such as --align or --frame then apply from their position on instead of to the whole label |

**Text format**

| Option | Description |
|---|---|
| `-m, --markdown` | Interpret texts as Markdown: \*\*bold\*\*, \*italic\*, ++underline++, \~\~strikethrough\~\~, \`code\`, --- (rule between lines), \!\[alt\](file.png) |
| `--latex` | Set LaTeX formulas between $ in texts, also with --markdown, e.g. '$R\_1 = 10\\,\\mathrm{k}\\Omega$' (single quotes); \\$ is the character $ |
| `--font <file>\|<name>` | Use font \<file\> or \<name\>\[:\<style\>...\]; auto = the built-in Roboto (default), also with styles, e.g. auto:bold |
| `--code-font <name>` | Font for inline code with --markdown; auto = the built-in Roboto Mono (default) |
| `--symbol-fonts <fonts>` | Fonts for characters the font lacks, separated by commas and searched in this order, e.g. 'Segoe UI Emoji,auto'; auto = the built-in ones (default) |
| `-s, --font-size <size>` (alias `--fontsize`) | Font size in pt, e.g. 8.5; auto (default) or 0: as large as the tape allows |
| `--min-font-size <pt>` | Smallest automatic font size of the texts (default 4) |
| `--max-font-size <pt>` | Largest automatic font size of the texts (0.01-144); none: no limit |
| `--text-threshold <percent>` | Coverage in percent from which a dot of text is black, 1-100 or auto (default: 44, 36 with --high-resolution); smaller is heavier |
| `--ligatures <standard\|all>` | Ligatures of the texts: standard (those of the font such as fi, default), all (also its optional ones, e.g. ff and st in Roboto) |
| `--direction <auto\|ltr\|rtl>` | Base direction of the lines of the texts, for mixed text from right to left: auto (from the first letter, default), ltr, rtl |

**Text layout (for all texts, with --multi-label for the following ones)**

| Option | Description |
|---|---|
| `-a, --align <left\|center\|right>` | Align the lines of the texts (default: left, right for text from right to left) and the shorter content with --overlay and --below (default: center) |
| `--valign <center\|top\|bottom>` | top/bottom: set the lines of the texts as a compact block at that edge, before --line-distribution; center (default): as --line-distribution says |
| `--line-distribution <around\|evenly\|between\|stack>` | Distribute the free space across the tape for the texts: around (margins half a gap, default), evenly (margins as gaps), between (no margins), stack (lines at the font's line spacing) |
| `--line-spacing <factor>` | Baseline distance of the texts as a factor of the font's line spacing (0.5-5, e.g. 1.2); auto: not set |
| `--line-gap <length>` | Added to the baseline distance of the texts: mm (default, e.g. 1.5), cm or px (e.g. 4px); 0-20 mm or 0-300 px; auto: not set |
| `--tight-lines` | Set the lines of the texts closer: descenders may reach down to the capitals of the next line, larger automatic font size |
| `--no-tight-lines` | Switch off --tight-lines |
| `--vbox <ink\|measure\|font\|cap>` | Line box of the texts for font size and position: ink (default), measure (measuring text), font (ascender to descender), cap (capitals, descenders outside) |
| `--measure-extra <characters>` | Characters added to the measuring text of --vbox measure for all texts, e.g. ÄÖÜ (at most 100) |
| `--max-length <length>` | Maximum length of the texts, the font gets smaller: mm (default), cm or px, e.g. 60 or 300px; 1-1000 mm; none: no limit |
| `--fixed-length <length>` | Fixed length of the texts, padded by -a, the font gets smaller: mm (default), cm or px, e.g. 60 or 300px; 1-1000 mm; none: off |
| `-W, --wrap` | Wrap the lines of the texts into --max-length or --fixed-length, as large as possible |
| `--no-wrap` (alias `--no-W`) | Switch off --wrap |
| `-r, --rotate` | Rotate the texts by --angle |
| `--no-rotate` (alias `--no-r`) | Switch off --rotate |
| `--rotate-repeat` | Rotate the texts by --angle and repeat them along --max-length or --fixed-length |
| `--no-rotate-repeat` | Switch off --rotate-repeat |
| `--angle <90\|180\|270\|-90>` | Angle of --rotate, --rotate-repeat and --vertical for the texts, counterclockwise (default 90) |
| `--vertical` | Print the texts with upright letters one below the other along the tape, each line a column |
| `--no-vertical` | Switch off --vertical |
| `--column-gap <length>` | Space between the columns of --vertical for the texts: mm (default), cm or px, 0-20 mm or 0-300 px; auto: half the font size |
| `-F, --flag` | Print the texts as flag labels for cables, --max-length or --fixed-length long, the text in each half |
| `--no-flag` (alias `--no-F`) | Switch off --flag |
| `--cable-diameter <length>` | Cable diameter of the flag labels for the wrap area: mm (default), cm or px, 1-50 mm; none: a tenth of the length |
| `--fold-marks` | Fold marks on the flag labels (default) |
| `--no-fold-marks` | No fold marks on the flag labels |

**Label**

| Option | Description |
|---|---|
| `--margin <length>` | Margin before and after the label: mm (default, e.g. 2.5), cm or px (e.g. 20px), one value or \<before\>:\<after\>; 2-127 mm or 14-900 px (28-1800 px with --high-resolution); auto: the default of the printer (default); with --write-png white columns in the image |
| `--feed <px>` | Margin before and after the label in px, like --margin \<px\>px |
| `--vmargin <length>` | Margin at the top and bottom for the texts, images and QR codes, counted from the edge of the tape: mm (default), cm or px, one value or \<top\>:\<bottom\>, e.g. 1 or 1mm:2mm |
| `--invert` | Print the texts, images, padding and lines white on black (not QR codes and cut marks) |
| `--no-invert` | Switch off --invert |
| `--frame[=<style>]` | Print one frame around all texts, images and other content, with --multi-label up to --no-frame: square (default), round, double, dashed, lines (only at the top and bottom), thick-thin, thin-thick (outer line first), thick-thin-round or thin-thick-round |
| `--no-frame` | No frame; with --multi-label the end of --frame |
| `--frame-stroke <length>` | Thickness of the lines of the frames, of the thin line if they differ: mm (default), cm or px, 0.1-10 mm or 1-100 px (default 2px) |
| `--mirror` | Mirror the label along the tape, e.g. for clear tape read through a window |
| `--full-width` | Use the whole width of the tape up to its edges, beyond the print area of the printer manual |
| `-M, --middlemark` | Print a 1mm mark at the top and bottom edge, in the middle of the finished label |
| `--qr-ecc <low\|medium\|quartile\|high>` | Error correction of QR codes: low, medium (default), quartile or high |
| `-f, --force` | Print with a warning instead of failing if an image or text does not fit (it is clipped), --vmargin has no effect or a QR code is hard to scan |

**Printing and cutting**

| Option | Description |
|---|---|
| `--copies <number>` | Sets the number of identical prints |
| `--sequence <from:to[:step]>` | Print one label for each number, which replaces {n} in texts, QR codes and image paths, e.g. 1:24, 01:24 (two digits) or 24:1; {{ and }} print braces |
| `--data <file>` | Print one label for each row of a table with tab-separated values (- for stdin); its first line names the columns, whose values replace {name} as with --sequence |
| `--require-tape <mm>` | Print only if a tape of this width in mm is in the printer, otherwise stop with an error: 3.5, 6, 9, 12, 18, 21, 24 or 36 |
| `-A, --auto-cut` (alias `--precut`) | Add a cut before the label (useful in chain mode for cuts with minimal waste) |
| `-8, --chain` | Skip final feed of label and any automatic cut |
| `--cut-every <n>` | With --copies, cut after every \<n\> labels (0-99, default 1; none or 0: only at the end) |
| `--halfcut` | Cut only the tape, not its backing, between labels (printers with a half cutter) |
| `--compensate-cut` | With automatic cutting, send the raster line twice that the printer loses when it stops to cut (PT-P710BT) |
| `-H, --high-resolution` (alias `--hires`) | Print with twice the resolution along the tape (printers that support it); the label keeps its length |

**Output and preview**

| Option | Description |
|---|---|
| `-w, --write-png <file>` (alias `--writepng`) | Instead of printing, write output to png \<file\> |
| `--tape-width <mm>` | Tape width in mm, use together with --write-png or --preview without a printer connected: 3.5, 6, 9, 12, 18, 21, 24 or 36 (36 needs --model) |
| `--force-tape-width <px>` | Set tape width in pixels, use together with --write-png or --preview without a printer connected |
| `-P, --preview` | Show the image and ask before printing or writing; with --tape-width or --force-tape-width and without --write-png only show it |

**Printer connection**

| Option | Description |
|---|---|
| `-U, --usb` | Print via USB (default) |
| `--usb-serial <serial\|auto>` (alias `--serial`) | Use the USB printer with this serial number (see --list-connected-usb), or auto (default) for the first one found |
| `-B, --bt-address <MAC\|auto>` | Print via Bluetooth (RFCOMM) to the paired printer \<MAC\> (see --list-bluetooth), or auto for the only paired one *(Linux only)* |
| `-N, --bt-channel <n\|auto>` | RFCOMM channel, or auto (default) to search channels 1-30 *(Linux only)* |
| `-B, --bt-port <port>` | Windows: Print via Bluetooth to the paired printer on serial port \<port\> (e.g. COM5)<br>macOS: Print via Bluetooth to the paired printer on serial port \<port\> (e.g. /dev/cu.PT-P710BT) *(Windows and macOS only)* |
| `--model <name>` | Printer model for Bluetooth and --tape-width (default PT-P710BT, see --list-supported) |
| `--timeout <seconds>` | Timeout waiting for the printer status; auto (default): 1, or a minimum known for the printer; none or 0: no limit |
| `--compress` | Send the raster lines compressed (PT-P710BT, PT-P750W); fewer bytes, e.g. for Bluetooth |
| `-L, --lp` | Print via lp to a CUPS printer *(Linux and macOS only)* |
| `--lp-dpi <dpi>` | Render resolution for --lp (default 203) *(Linux and macOS only)* |
| `--lp-width-px <px>` | Tape width in pixels for --lp (default 203) *(Linux and macOS only)* |
| `--lp-options <options>` | Additional arguments for lp (split like a shell) *(Linux and macOS only)* |

**Configuration**

| Option | Description |
|---|---|
| `--config <file>` | Read this configuration file |
| `--no-config` | Do not read a configuration file |
| `--show-config` | Show the effective configuration as TOML with where each value comes from, with --verbose also the defaults; prints nothing |
| `--no-multi-label` | Switch off multi-label from the configuration |
| `--no-markdown` (alias `--no-m`) | Switch off markdown from the configuration |
| `--no-latex` | Switch off latex from the configuration |
| `--no-mirror` | Switch off mirror from the configuration |
| `--no-full-width` | Switch off full-width from the configuration |
| `--no-middlemark` (alias `--no-M`) | Switch off middlemark from the configuration |
| `--no-auto-cut` (alias `--no-A`) | Switch off auto-cut from the configuration |
| `--no-chain` (alias `--no-8`) | Switch off chain from the configuration |
| `--no-halfcut` | Switch off halfcut from the configuration |
| `--no-compensate-cut` | Switch off compensate-cut from the configuration |
| `--no-high-resolution` (alias `--no-H`) | Switch off high-resolution from the configuration |
| `--no-preview` (alias `--no-P`) | Switch off preview from the configuration |
| `--no-compress` | Switch off compress from the configuration |
| `--no-quiet` (alias `--no-q`) | Switch off quiet from the configuration |
| `--no-debug` | Switch off debug from the configuration |

**Information and messages**

| Option | Description |
|---|---|
| `--info` | Show info about detected tape |
| `--list-supported` | Show printers supported by this version, with --verbose their properties |
| `--list-symbols [<word>...]` | Find built-in symbols by English words, e.g. battery, or list the group \<word\>; without \<word\>: show the groups, with --force all symbols; with --verbose also the search words, with --preview also as a picture |
| `--list-fonts [<word>...]` | List the fonts for --font, --code-font and --symbol-fonts, with \<word\> only those with it in the name, e.g. mono; a word with a colon is a property, e.g. :mono, :handwriting, :thai,lao or :chars=ÄÖ; without one for the script only fonts for Latin letters and symbols, :all for all; one line per family, with --force also its members; with --verbose also the files, with --preview also as a picture with the text of -t in the size of -s |
| `--list-connected-usb` (alias `--list-connected`) | Show the connected USB printers and their serial numbers, with --verbose also USB ID and access |
| `--list-bluetooth` | Show the paired Bluetooth printers and their addresses (for -B), with --verbose also their state *(Linux only)* |
| `--list-ports` | Show the serial ports, e.g. of paired Bluetooth printers (for --bt-port), with --verbose also their USB device or Bluetooth address *(Windows and macOS only)* |
| `-q, --quiet` | Print nothing but errors and the requested output |
| `-v, --verbose` | Show more: the properties of --list-supported, the search words of --list-symbols, the files of --list-fonts, USB ID and access with --list-connected-usb, the state of paired Bluetooth printers, the details of serial ports, the build with --version, all keys with --show-config, a line per label of a series or copies |
| `--debug` | Enable debug output |
| `-h, --help` | Give this help list |
| `--usage` | Give a short usage message |
| `-V, --version` | Print program version, with --verbose also the build |

<!-- end of the generated options -->

The man page `man/pt-print.1` (macOS: `man/macos/pt-print.1`) describes the same options, the configuration file and examples.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Success (also: nothing to do, help, info) |
| 1 | Invalid options or values, configuration file, status, rendering, preview declined, `lp` |
| 2 | Finalizing, cutting or printing failed |
| 5 | Printer not found or not accessible, Bluetooth connection failed |
| 64 | Unknown option or syntax error |

Scripts should rely on exit codes, not on message texts.

## Installation

Install a prebuilt release; to build `pt-print` yourself, see [Building](#building).

### Linux

Packages for x86_64 and aarch64 are attached to every GitHub release; the binary of the tarball and the `.deb` needs glibc 2.39 or newer (Fedora 40, Debian 13, Ubuntu 24.04). Check a download first: `sha256sum -c SHA256SUMS --ignore-missing` in the folder with the downloaded files.

- **Fedora 45** (RPM from COPR):

  ```sh
  sudo dnf copr enable scit0/pt-print
  sudo dnf install pt-print
  ```

- **Debian/Ubuntu** (untested): download `pt-print_<version>_<arch>.deb` (`amd64` or `arm64`) from the release and install it with `sudo apt install ./pt-print_<version>_<arch>.deb`.

- **Other distributions** (tarball): download `pt-print-<version>-linux-<arch>.tar.gz` (`x86_64` or `aarch64`) and install binary, man page and udev rule:

  ```sh
  tar xzf pt-print-<version>-linux-<arch>.tar.gz
  cd pt-print-<version>-linux-<arch>
  sudo install -Dm755 pt-print /usr/local/bin/pt-print
  sudo install -Dm644 pt-print.1 /usr/local/share/man/man1/pt-print.1
  sudo install -Dm644 20-usb-pt-print-permissions.rules /etc/udev/rules.d/20-usb-pt-print-permissions.rules
  sudo udevadm control --reload-rules
  sudo udevadm trigger --subsystem-match=usb --attr-match=idVendor=04f9
  ```

The RPM and the `.deb` install the udev rule (see [USB access](#usb-access)) and recommend `bluez` (Bluetooth, preinstalled on Fedora Workstation) and `cups-client` (`-L`). For `-P` you need `xdg-utils` and an image viewer. The default fonts Roboto and Roboto Mono are built in. `pt-print` and the C version `ptouch-print` can be installed side by side.

### Windows

Windows 11 on x86_64 or ARM64. USB and Bluetooth are tested with a PT-P710BT on x86_64. **ARM64 is not tested on a device yet**: please report whether it works.

- Install: unpack `pt-print-<version>-windows-<arch>.zip` from the GitHub release (check it first: `Get-FileHash -Algorithm SHA256 <zip>` must match the line in `SHA256SUMS` of the release) and put `pt-print.exe` into a folder in `PATH`. No further installation is needed. Up to v0.2.3 the program ends without any output (exit code `-1073741515`) if the Visual C++ runtime is missing: use a newer release or install it with `winget install --id Microsoft.VCRedist.2015+.x64 -e` (ARM64: `.arm64`). Building see [Building on Windows](#building-on-windows). The program is not signed: on first start SmartScreen may warn "Windows protected your PC"; choose "More info" and "Run anyway".
- USB: no driver change is needed. `pt-print` uses the printer driver Windows installs (`usbprint`); a printer appears as `PT-P710BT found on USB, serial …`. If it cannot be opened (`cannot open PT-…`), another program (e.g. P-touch Editor or a running print job in the Windows print queue) may be using it: close it and try again.
- Bluetooth: pair the printer in Settings → Bluetooth & devices. Windows creates a serial port for it: Settings → Bluetooth & devices → Devices → More Bluetooth settings → COM Ports, the "Outgoing" port of the printer, e.g. `COM5`; `pt-print --list-ports` shows it as `COM5 (bluetooth, outgoing)`, with `-v` also the address of the printer (`COM5 (bluetooth, outgoing)	EC:79:49:00:11:22`) and for a USB serial adapter its USB ID, manufacturer and product (`COM7	usb 0403:6001	FTDI	FT232R USB UART`). The incoming port does not work for printing and is refused. If the printer is off, the connection fails after about 13 seconds. Print with `pt-print --bt-port COM5 'Hello'`, or store `transport = "bluetooth"` and `bt-port = "COM5"` in the configuration file.
- No `-L` (no `lp` on Windows): write a PNG with `-w` instead.
- Version: `pt-print --version`, or in Explorer under Properties → Details of `pt-print.exe` (product name, file and product version, description). The program has its own icon and runs without elevation; non-ASCII and long paths work (long paths need `LongPathsEnabled` in Windows).
- Line breaks in PowerShell: `` pt-print "foo`nbar" `` or `pt-print 'foo\nbar'`; in `cmd.exe`: `pt-print "foo\nbar"` or `-n`.

### macOS

macOS 27.2 or newer on Apple Silicon. USB and Bluetooth are tested with a PT-P710BT on macOS 27.3.

- Install with Homebrew; the repository is the tap. The formula [`pt-print`](HomebrewFormula/pt-print.rb) installs the finished program of the latest release and the man page (`brew upgrade` updates it).

  ```sh
  brew tap scito/pt-print https://github.com/scito/pt-print
  brew install scito/pt-print/pt-print
  ```

- To build the same release from source instead, install the formula [`pt-print-source`](HomebrewFormula/pt-print-source.rb) (Homebrew installs Rust for the build). Only one of the two can be installed. To change, run `brew uninstall pt-print` first: Homebrew reports the conflict (`conflicting formulae are installed`) only after it has downloaded Rust.

  ```sh
  brew install scito/pt-print/pt-print-source
  ```

- Or install the tarball of the GitHub release without Homebrew (`<version>` e.g. `v0.2.5`). It is not notarized by Apple; downloaded with `curl` it normally starts without further steps:

  ```sh
  curl -LO https://github.com/scito/pt-print/releases/download/<version>/pt-print-<version>-macos-arm64.tar.gz
  curl -LO https://github.com/scito/pt-print/releases/download/<version>/SHA256SUMS
  shasum -a 256 -c SHA256SUMS --ignore-missing
  tar xzf pt-print-<version>-macos-arm64.tar.gz
  cd pt-print-<version>-macos-arm64
  sudo mkdir -p /usr/local/bin /usr/local/share/man/man1
  sudo install -m 755 pt-print /usr/local/bin/
  sudo install -m 644 pt-print.1 /usr/local/share/man/man1/
  ```

  macOS marks files downloaded with a browser and blocks the program ("pt-print" Not Opened: Apple could not verify "pt-print" is free of malware …). After checking the checksum, remove the mark before the installation with `xattr -d com.apple.quarantine pt-print`, or allow the program in System Settings → Privacy & Security.
- Building without Homebrew see [Building on macOS](#building-on-macos).
- USB: no driver is needed. If the printer cannot be opened (`cannot open PT-…`), another program or driver may be using it: quit P-touch Editor and remove a Brother printer queue for this printer in System Settings → Printers & Scanners.
- Bluetooth: pair the printer in System Settings → Bluetooth. macOS creates a serial port `/dev/cu.<name>` (`pt-print --list-ports`, with `-v` also the USB ID, manufacturer and product of USB serial adapters); print with `pt-print --bt-port /dev/cu.PT-P710BT… 'Hello'`. The printer does not need to be shown as *connected* there: `pt-print` opens the port itself.
- If the printer cannot be paired (again): unplug the USB cable, switch Bluetooth off on other devices that are paired with the printer, and switch the printer off and on. Remove the printer in System Settings → Bluetooth ("Forget This Device") and pair it again; the PIN, if asked for, is `0000`. If that does not help, pair it in the terminal with [`blueutil`](https://github.com/toy/blueutil). The second command restarts the Bluetooth service of macOS, which briefly disconnects all Bluetooth devices; `--inquiry` shows the address of the printer:

  ```sh
  brew install blueutil
  sudo pkill bluetoothd
  blueutil --inquiry
  blueutil --unpair <address>
  blueutil --pair <address> 0000
  ```

- `-L` works as on Linux (CUPS `lp` is part of macOS); `-P` opens the label in Preview.

### Shell completion

In Bash, Zsh, Fish and PowerShell the Tab key completes options, their values and file names, and also fonts, the paired Bluetooth printers and the serial numbers of the USB printers: `pt-print --font Dej<Tab>`, `pt-print -B <Tab>`. Without an answer within half a second there are no suggestions.

The RPM, the `.deb` and Homebrew install it (Bash needs the package `bash-completion`); open a new terminal afterwards. For PowerShell, the tarball and `cargo install`, add one line to the profile of your shell; `pt-print` must be in `PATH`:

| Shell | File | Line |
|---|---|---|
| Bash | `~/.bashrc` | `eval "$(COMPLETE=bash pt-print)"` |
| Zsh | `~/.zshrc`, after `compinit` | `eval "$(COMPLETE=zsh pt-print)"` |
| Fish | `~/.config/fish/completions/pt-print.fish` | `COMPLETE=fish pt-print \| source` |
| PowerShell | the file in `$PROFILE` | see below |

```powershell
$env:COMPLETE = 'powershell'; pt-print | Out-String | Invoke-Expression; $env:COMPLETE = $null
```

PowerShell 7 and Windows PowerShell 5.1 have separate profiles; `notepad $PROFILE` opens the one of the running version (create its folder if it is missing). If Windows does not run the profile ("running scripts is disabled on this system"), allow it with `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`. Windows PowerShell 5.1 suggests nothing after `-`, `--` or `-a`: type at least one letter after `--`. In a list of fonts, start with a quote for names with spaces: `--symbol-fonts "auto,Segoe<Tab>`.

### USB access

`pt-print` opens the printer's USB device node `/dev/bus/usb/<bus>/<device>` directly, so your user needs write access to it. The bus number depends on the USB port; the device number changes every time the printer is plugged in or switched on. The udev rule [`udev/20-usb-pt-print-permissions.rules`](udev/20-usb-pt-print-permissions.rules) grants access (`MODE="0660", GROUP="lp", TAG+="uaccess"`) for every printer of the device table to the user at the local seat and to members of the group `lp`, e.g. a service such as a web interface or print server (`sudo usermod -aG lp <user>`); the packages install it, otherwise see [Linux](#linux) or [Building](#building); it is generated from the device table. `pt-print --list-connected-usb -v` shows whether you have access (`access ok` or `no access, …`). Without the rule, a one-off ACL works until the printer is unplugged or switched off: `sudo setfacl -m u:$USER:rw /dev/bus/usb/001/007` (bus and device from `lsusb -d 04f9:`).

The kernel driver `usblp` claims many Brother printers as `/dev/usb/lp0`. `pt-print` detaches it itself before printing; nothing else is needed. If another program keeps using it, unload it until the next reboot with `sudo rmmod usblp`, or keep it from loading with `echo 'blacklist usblp' | sudo tee /etc/modprobe.d/no-usblp.conf` (this also affects other USB printers).

### Bluetooth

`pt-print` connects over RFCOMM to a printer that is already paired. Pair it once with `bluetoothctl` (printer switched on, Bluetooth enabled on the printer):

```sh
bluetoothctl
[bluetooth]# scan on                 # wait until "PT-P710BT…" appears with its address
[bluetooth]# pair EC:79:49:00:11:22
[bluetooth]# trust EC:79:49:00:11:22
[bluetooth]# quit
```

Instead of `bluetoothctl` you can pair the printer in the Bluetooth settings of your desktop, e.g. KDE Plasma (System Settings → Bluetooth → Add New Device) or GNOME (Settings → Bluetooth). The printer does not need to be shown as *connected* there: `pt-print` opens its own RFCOMM connection for every print, so it is enough that the printer is listed as a paired device.

`--list-bluetooth` shows the paired printers with their addresses (needs `bluetoothctl` of the package `bluez`):

```console
$ pt-print --list-bluetooth
EC:79:49:00:11:22	PT-P710BT1234
```

It recognizes them by their name, so a renamed printer is missing; `bluetoothctl devices Paired` shows all paired devices. With `-v` it also shows whether each printer is connected (e.g. to another program), trusted, and offers the serial port profile that printing needs; it does not connect to them:

```console
$ pt-print --list-bluetooth -v
EC:79:49:00:11:22	PT-P710BT1234	not connected	trusted	serial port
```

With one paired printer `-B auto` finds it by itself and takes the model from its name (`--model` overrides it); with several it lists them and stops. Or print with the address. Without `-N` the RFCOMM channel is searched (channels 1-30), `-N <n>` skips the search:

```sh
pt-print -B auto -t Hallo                                   # the only paired printer
pt-print -B EC:79:49:00:11:22 --info
pt-print -B EC:79:49:00:11:22 -N 2 -t Hallo                 # printer on RFCOMM channel 2
pt-print -B EC:79:49:00:11:22 --model PT-P750W -t Hallo   # other model: device profile, untested
```

`-N auto` tries channels 1 to 30 and reports `found printer on channel <n>`; a channel that connects but does not answer costs `--timeout` seconds (at least 1 s). Put the channel it finds into `-N` or the configuration file to skip the search next time.

Store address and channel in the [configuration file](#configuration) (`transport = "bluetooth"`) to print without `-B`; without `bt-address` it uses the only paired printer, as `-B auto`. Over Bluetooth `pt-print` waits after every label until the printer reports "printing completed" (at most 30 s per message), except after the last one with `--chain` on models without a Brother reference; for the PT-P910BT, PT-E310BT and PT-E560BT it waits only after the last label. The PT-P710BT and PT-P750W wait over USB too, also with `--chain`, so commands can follow each other without a pause.

If the connection fails with `Permission denied` although the printer is paired, the printer has lost the pairing while the computer still keeps the old key, e.g. after the printer was paired with another device (a phone with the Brother app) or was reset; Linux reports the rejected authentication as "permission denied". It is not a problem with file permissions. `bluetoothctl info EC:79:49:00:11:22` still shows `Paired: yes` then. Remove the pairing and pair again (printer switched on):

```sh
bluetoothctl remove EC:79:49:00:11:22
bluetoothctl
[bluetooth]# scan on                 # wait until "PT-P710BT…" appears
[bluetooth]# pair EC:79:49:00:11:22
[bluetooth]# trust EC:79:49:00:11:22
[bluetooth]# scan off
[bluetooth]# quit
```

In the desktop settings, remove the printer and add it again. If it still fails, run `sudo btmon` in a second terminal while `pt-print` connects: `Authentication Failure` or `PIN or Key Missing` confirms a pairing problem.

## Building

Linux (Fedora 45; Windows and macOS see [Building on Windows](#building-on-windows) and [Building on macOS](#building-on-macos)):

- Build: `cargo` and `rust` from Fedora 45 (`sudo dnf install cargo rust`; the minimum version is `rust-version` in `Cargo.toml`, it follows Fedora's Rust updates). No `-devel` packages are needed. Without Bluetooth: `cargo build --release --no-default-features`.
- Runtime: as for the [packages](#linux): `bluez` for Bluetooth (preinstalled on Fedora Workstation); `cups-client` for `-L`; `xdg-utils` and an image viewer for `-P`. The default fonts Roboto and Roboto Mono are built in.
- Debian/Ubuntu (untested): `bluez`, `cups-client`, `xdg-utils`.

The simplest way is the build script for your platform. It runs all checks (formatting, lints, tests, `cargo deny`), builds the release binary and, if asked, installs it:

```sh
scripts/build.sh                     # Linux, plus Windows if the MinGW target is installed
scripts/build.sh --install           # and install system-wide: /usr/bin/pt-print, man page, udev rule, shell completion (sudo)
scripts/build.sh --install-user      # or for your user: ~/.local/bin/pt-print, man page, completion for Bash and Fish
scripts/build.sh --no-test           # skip the checks
scripts/build.sh --update            # update the dependencies first and commit them if the checks pass, see "Updating dependencies"
scripts/build.sh --clean-dev         # only delete the debug build (target/debug); --clean: all of target/
scripts/build-macos.sh --install     # macOS: install to the Homebrew prefix or /usr/local
```

`scripts/build.sh --help` lists all options; the Windows build is described in [Building on Windows](#building-on-windows) (on Windows itself: `scripts\build-windows.ps1`), the macOS build in [Building on macOS](#building-on-macos).

Without the scripts, build and install system-wide by hand (binary, man page, udev rule):

```sh
cargo build --release
sudo install -Dm755 target/release/pt-print /usr/bin/pt-print
sudo install -Dm644 man/pt-print.1 /usr/share/man/man1/pt-print.1
sudo install -Dm644 udev/20-usb-pt-print-permissions.rules /etc/udev/rules.d/20-usb-pt-print-permissions.rules
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=usb --attr-match=idVendor=04f9
```

Or for your user only (the udev rule still needs root; see [USB access](#usb-access)):

```sh
cargo install --locked --path crates/pt-print    # to ~/.cargo/bin
install -Dm644 man/pt-print.1 ~/.local/share/man/man1/pt-print.1
```

`~/.cargo/bin` must be in `PATH`. `man` finds pages in `~/.local/share/man` when `~/.local/bin` is in `PATH`; otherwise add it to `MANPATH`: `export MANPATH="$HOME/.local/share/man:"`. `pt-print` and the C version `ptouch-print` can be installed side by side.

### Building on Windows

Build on Windows with `cargo install --locked --path crates/pt-print` (Rust with the MSVC toolchain), or cross-build it on Linux (Fedora 45, x86_64 only):

```sh
sudo dnf install rust-std-static-x86_64-pc-windows-gnu mingw64-gcc mingw64-winpthreads-static
cargo build --release --target x86_64-pc-windows-gnu
x86_64-w64-mingw32-strip target/x86_64-pc-windows-gnu/release/pt-print.exe   # optional, smaller
```

`scripts/build.sh` does the same after the Linux build. On Windows itself, `scripts\build-windows.ps1` runs the checks and builds with the MSVC toolchain for the machine's architecture (`-Update` updates and commits the dependencies first, `-Zip` packs the release ZIP, `-Install` copies `pt-print.exe` to `%LOCALAPPDATA%\Programs\pt-print` and adds it to the user `PATH`): `powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1`.

The result is `target/x86_64-pc-windows-gnu/release/pt-print.exe`; it needs only DLLs that come with Windows. With `rustup` instead of the Fedora packages, install the target with `rustup target add x86_64-pc-windows-gnu` (`mingw64-gcc` is still needed as linker). The release ZIPs are built natively with the MSVC toolchain (`x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`) by the release workflow, with the C runtime linked statically (`.cargo/config.toml`; a set `RUSTFLAGS` replaces this); ARM64 cannot be cross-built this way.

### Building on macOS

- Build from the repository with `scripts/build-macos.sh` (runs the checks, builds `target/release/pt-print`); `--update` updates and commits the dependencies first, `--install [prefix]` installs binary and man page to the Homebrew prefix or `/usr/local`.
- Without the script: `cargo install --locked --path crates/pt-print` and the man page `man/macos/pt-print.1`.

## Troubleshooting

- **`No P-Touch printer found on USB (remember to put switch to position E)`**: the printer is off, not connected, or in P-Lite mode (switch to "E"). `lsusb -d 04f9:` lists Brother devices.
- **`cannot open PT-…: permission denied: /dev/bus/usb/…`** (exit code 5): the udev rule is missing or not yet applied; see [USB access](#usb-access). Unplug and plug in the printer after installing the rule.
- **`could not connect to bluetooth device … : Host is down`**: the printer is off, out of range, or Bluetooth is disabled on the printer; check the pairing with `bluetoothctl info <MAC>`.
- **`could not connect to bluetooth device … : permission denied: Permission denied (os error 13)`**: the printer rejects the stored pairing key (it was paired with another device or reset); remove the pairing and pair again, see [Bluetooth](#bluetooth).
- **The printer cannot be paired on macOS**: see [macOS](#macos).
- **`no status reply on bluetooth channel N`**: the printer uses another RFCOMM channel than the one given with `-N` (leave `-N` out to search it), or another program or device is connected to it.
- **`no status reply on any bluetooth channel (1-30)`** (`-N auto`): the printer is busy printing, or another program or device is connected to it.
- **`no media (no tape or cover open)`** or another printer error: insert a tape cassette and close the cover. The PT-P710BT reports an open cover as "no media" too, and if the cover was opened while printing, even after it is closed again: then switch the printer off and on. `pt-print --info` shows all errors that the printer reports.
- **`no glyph for '…'`**: neither the font nor the built-in fonts for symbols and emoji have this character; choose a font that has it with `--font`, or print an empty box with `-f`.
- **`font '…' not found`**: the font chosen with `--font`, `--code-font`, `--symbol-fonts` or in the configuration file is not installed (`pt-print --list-fonts` shows the available fonts). A font that the settings of fontconfig replace by another one, on Fedora `Nimbus Mono PS`, works with its file: `--font /usr/share/fonts/urw-base35/NimbusMonoPS-Regular.otf`. `auto`, Roboto and Roboto Mono are always available.
- **`lp command not found`**: install `cups-client`. `lp command exited …` shows the message of `lp`, e.g. an unknown printer name in `--lp-options '-d …'` (`lpstat -p` lists the printers).
- **`--preview requires a graphical environment`**: `-P` needs a desktop session; over SSH write a PNG with `-w` instead.

## Development

```sh
cargo build
cargo test --workspace --all-features      # all tests without hardware, with doc tests
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --target x86_64-pc-windows-gnu -- -D warnings   # Windows code
cargo deny check
scripts/fr-coverage.sh                     # requirement -> test overview
cargo llvm-cov --workspace --all-features --ignore-filename-regex 'transport/src/usb\.rs$'
                                           # line coverage as in the badge (needs cargo-llvm-cov)
UPDATE_GOLDEN=1 cargo test                 # regenerate golden images, man pages, udev rule and the
                                           # options in this README (review them!)
scripts/check.sh                           # all CI checks at once, with a summary that repeats the
                                           # errors (--quick: fmt, clippy, tests, design rules);
                                           # cargo-deny and reuse if installed; logs: target/check/
```

### Updating dependencies

Dependabot opens a pull request every day for new versions of the Cargo dependencies and the GitHub Actions ([`.github/dependabot.yml`](.github/dependabot.yml)): minor and patch updates grouped in one PR, which is merged automatically when CI is green, also on macOS ([`dependabot-automerge.yml`](.github/workflows/dependabot-automerge.yml)); major updates one by one, merged after a review.

`scripts/deps.sh` does the rest (`cargo-edit` is needed for major versions: `cargo install --locked cargo-edit`):

```sh
scripts/deps.sh status           # what is outdated, also the built-in fonts? (also: scripts/build.sh --outdated)
scripts/deps.sh update           # compatible updates: cargo update, docs/dependencies.md, checks
scripts/deps.sh upgrade          # new major versions in Cargo.toml, on a branch deps/upgrade-<date>
scripts/deps.sh upgrade nusb     # only some crates (also: scripts/build.sh --upgrade nusb)
scripts/deps.sh update --no-commit   # do not ask whether to commit (also for upgrade)
scripts/deps.sh msrv --set       # raise rust-version to the Rust of Fedora 45
```

- **Compatible updates** (`cargo update`) change only `Cargo.lock` and stay within the version ranges of `Cargo.toml` (`0.2` → `0.2.x`, `1.4` → `1.x`).
- **Major versions** (`cargo upgrade --incompatible`) change `Cargo.toml` and often the code. Some crates are held back on purpose to avoid two versions in the build (e.g. `windows-sys` at the version `etcetera`, `opener` and `tempfile` use); `cargo deny check` reports such duplicates. Every new major version and every new crate is reviewed per NFR-11.
- **Commit**: when the checks passed, `update` and `upgrade` ask whether to commit: `update` only `Cargo.lock` and `docs/dependencies.md`, `upgrade` all changes. If a check failed, with `--no-commit` or without a terminal, there is no question and no commit. Nothing is pushed.
- **Documentation**: the test `nfr_11_dependencies_documented` compares the table "In use" of [`docs/dependencies.md`](docs/dependencies.md) with `Cargo.lock`. Compatible versions are written with `UPDATE_GOLDEN=1 cargo test -p architecture-tests --test dependencies` (`deps.sh update` does it); a new crate, a removed one or a new major version fails until its row is updated by hand after the review. Dependabot major PRs therefore need a commit with the updated row.
- **Built-in fonts**: `deps.sh status` compares them with their newest releases; how to update them: [`tests/fonts/README.md`](tests/fonts/README.md#updating).
- **MSRV**: `rust-version` is the Rust version Fedora 45 ships (NFR-03), so the build with `dnf install cargo rust` always works. Fedora updates Rust about every 6 weeks; `deps.sh status` shows when the MSRV can follow, `deps.sh msrv --set` raises it (the CI job MSRV reads it from `Cargo.toml`). Cargo picks only dependency versions that support the MSRV.

`scripts/build.sh` (Linux and Windows), `scripts/build-windows.ps1` and `scripts/build-macos.sh` leave the dependencies as they are. With `--update` (Windows: `-Update`) they run `cargo update`, adapt the versions in `docs/dependencies.md` and, if the checks pass, commit these two files without asking before the release build, so the version of the program has no `-dirty` because of them. They do not commit with `--no-test` (`-NoTest`) or if one of the files was already changed. A highlighted hint at the end shows the commit, or why there is none. Nothing is pushed.

### Releases

`scripts/release.sh [X.Y.Z]` prepares a release: it checks the working tree and the changelog, runs `scripts/check.sh`, commits "chore: release X.Y.Z" (changelog heading with date, version in the RPM spec and the man pages), tags `vX.Y.Z` and commits the version bump to the next minor version (`--next` for another one, `--no-bump` for no version bump after the tag, `--force` to release without changelog entries or to replace the existing tag of the latest version). At the end it shows until when the COPR token is valid (see [COPR](#copr)) and asks whether to push the branch and the tag (`[Yn]`, Enter pushes); `--no-push` suppresses the question and pushes nothing, as does a run without a terminal. The push (by hand: `git push origin <branch> vX.Y.Z`) starts the release workflow. Publishing the draft starts [`homebrew.yml`](.github/workflows/homebrew.yml), which sets URLs and sha256 in both Homebrew formulas (`scripts/homebrew-formula.sh`) and commits them to the default branch, and [`copr.yml`](.github/workflows/copr.yml), which builds the RPMs for Fedora (see [COPR](#copr)).

On a tag `v*` the workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) builds the Windows ZIPs (x86_64, ARM64), the Linux tarballs and `.deb` packages (x86_64, aarch64, natively on Ubuntu 24.04), the macOS tarball (arm64, `scripts/package-macos.sh`), the source RPM for COPR, one SBOM per platform and architecture (`*.cdx.json`, CycloneDX 1.5 with `cargo-cyclonedx`: crates, versions, licenses, checksums) and `SHA256SUMS`, and creates a **draft** release with these files. `scripts/release-notes.sh` writes its notes: introduction, changes (changelog entries, the pull requests merged since the previous tag and a link to the commit log) and installation. Check the draft on GitHub and publish it by hand.

`scripts/package-linux.sh tarball|deb|srpm|rpm` builds the Linux packages locally into `dist/` (tarball and `.deb` from `target/release/pt-print`; `.deb` needs `cargo install --locked cargo-deb`, the RPM `sudo dnf install rpm-build systemd-rpm-macros`). The RPM spec is [`packaging/rpm/pt-print.spec`](packaging/rpm/pt-print.spec), the `.deb` is described in `[package.metadata.deb]` of [`crates/pt-print/Cargo.toml`](crates/pt-print/Cargo.toml); CI builds and installs both on every push. Verify a download with `sha256sum -c SHA256SUMS --ignore-missing`.

Documentation: [`docs/specification.md`](docs/specification.md) (requirements), [`docs/architecture.md`](docs/architecture.md), [`docs/code-style.md`](docs/code-style.md), [`docs/dependencies.md`](docs/dependencies.md), [`docs/adr/`](docs/adr/README.md).

### COPR

The RPMs for Fedora are in the COPR project [`scit0/pt-print`](https://copr.fedorainfracloud.org/coprs/scit0/pt-print/) with the chroots `fedora-45-x86_64` and `fedora-45-aarch64`. When a release is published, the workflow [`copr.yml`](.github/workflows/copr.yml) sends the source RPM of the release to COPR and waits for the result. Start it again by hand, e.g. after a failure:

```sh
gh workflow run copr.yml -f tag=vX.Y.Z
```

Or build without GitHub: `copr-cli build scit0/pt-print pt-print-<version>-1.*.src.rpm` (`sudo dnf install copr-cli`).

**Renew the API token.** The token expires after 180 days; `scripts/release.sh` shows the date from `~/.config/copr` and warns from 30 days before. The workflow uses a copy of this file, the repository secret `COPR_CONFIG`, so always update both:

1. Log in at <https://copr.fedorainfracloud.org/api/>, generate a new token and copy the whole block from `[copr-cli]` to the line `# expiration date: …` into `~/.config/copr`.
2. Protect the file and check the token (prints the account name):

   ```sh
   chmod 600 ~/.config/copr
   copr-cli whoami
   ```

3. Update the secret and check its date:

   ```sh
   gh secret set COPR_CONFIG --repo scito/pt-print < ~/.config/copr
   gh secret list --repo scito/pt-print
   ```

The token gives access to the whole COPR account: never commit it or paste it into an issue or a log.

**New Fedora version.** COPR builds only for the chroots enabled in the project. The workflow adds those of a new Fedora version itself once it is released (not for betas) and COPR offers them; it never removes one:

- every Monday: new chroots are enabled and the latest release is built for them;
- with every release, before the build. GitHub stops the weekly run after 60 days without activity in the repository; enable it again with `gh workflow enable copr.yml`.

`scripts/copr-chroots.sh` shows the missing chroots without changing anything, `--add` enables them. If the build for a new version fails, fix the cause and start the workflow by hand (above); the weekly run does not repeat it.

Fedora 45 stays the reference version of the project (MSRV, CI) until its end of life (FR-INS-04).

## Comparison with related projects

<!-- Keep up to date: update this section in the same change as every new feature (AGENTS.md). -->

- **`ptouch-print`** (C) by Dominic Radermacher: repository <https://git.familie-radermacher.ch/linux/ptouch-print.git>, project page <https://dominic.familie-radermacher.ch/projekte/ptouch-print/>. Usage notes for it (PT-D450 on Linux, USB, examples): <https://github.com/HenrikBengtsson/brother-ptouch-label-printer-on-linux> by Henrik Bengtsson (documentation, not a program).
- **`pt-p710bt-label-maker`** (Python) by Jason Antman: <https://github.com/jantman/pt-p710bt-label-maker>.

State of the comparison: 2026-12-31 (`ptouch-print` `master` 657ef66, `pt-p710bt-label-maker` 7dc364f).

**Main differences.** In short: `ptouch-print` is "less is more", `pt-print` is "more is more". `pt-print` keeps the command line of `ptouch-print` and adds Bluetooth, `lp`, preview, Markdown, LaTeX formulas, QR codes, a configuration file, Windows and macOS. `ptouch-print` is the small original for Linux and USB. `pt-p710bt-label-maker` is built around the PT-P710BT and has layout modes for cable flags, rotated and repeated text and patch panels, and 1D barcodes; it does not read the tape width from the printer. `pt-print` has these layout modes too, except patch panels.

| | `pt-print` | `ptouch-print` | `pt-p710bt-label-maker` |
|---|---|---|---|
| Language | Rust | C | Python 3 |
| Platforms | Linux, Windows 11, macOS | Linux | Linux |
| Printers | 33 entries: those of `ptouch-print` plus PT-P900, PT-P950NW, PT-P910BT, with their properties (`--list-supported -v`); tested: PT-P710BT | 30 entries | PT-P710BT (PT-E550W, PT-P750W untested) |
| USB | yes, without libusb; `usblp` is detached automatically; one of several printers by serial number (`--usb-serial`, alias `--serial`; `--list-connected-usb`, alias `--list-connected`) | yes (libusb); one of several printers by serial number (`--serial`, `--list-connected`) | yes (pyusb); `usblp` must be unloaded or unbound by a udev rule |
| Bluetooth | yes (Linux RFCOMM; Windows/macOS serial port), channel search by default, list of the paired printers with their state (`--list-bluetooth`, `-v`, Linux), serial ports with their details (`--list-ports`, `-v`, Windows/macOS), the only paired one without its address (`-B auto`, Linux) | no | yes (PyBluez, RFCOMM) |
| CUPS `lp` | yes (`-L`, not on Windows) | no | yes (`-L`) |
| Shell completion | Bash, Zsh, Fish and PowerShell, also fonts and connected printers | no | no |
| Tape width | read from the printer, on request only a certain one (`--require-tape`); without a printer `--tape-width` in mm or `--force-tape-width` in px | read from the printer | given with `-T` |
| Text | any number of lines (as many as fit at 4 pt), automatic size to 0.1 pt, Unicode characters by code point (`\u03a9`), text from right to left such as Farsi (`--direction`), sizes with decimals (`--font-size 8.5`), fonts and sizes per line (`--multi-label`), alignment, vertical placement (`--line-distribution`, `--valign`, `--line-spacing`, `--line-gap`, `--vbox`, `--tight-lines`; common baselines with `--vbox measure`), maximum or fixed length per text block (`--max-length`, `--fixed-length`), balanced word wrap into that length (`-W`), rotated text (`-r`, `--angle` 90/180/270) and rotated repeated text (`--rotate-repeat`, the copies continue the line spacing), vertical text with upright letters (`--vertical`, several columns with `--column-gap`), flag labels for cables (`-F`, wrap area from `--cable-diameter`, fold marks, copies placed by `-a`, also rotated), font size limits (`--max-font-size`, `--min-font-size`), font styles, inline Markdown (`-m`), LaTeX formulas (`--latex`), text from files or stdin (`.txt`, `.md`, `-`, `--text-file`); the same text weight as `ptouch-print` (hinting as FreeType), adjustable with `--text-threshold` | up to 4 lines, automatic size in whole points, alignment; libgd with FreeType | largest size that fits, word wrap, maximum length, rotated, rotated and repeated, patch panel, cable flag |
| Images | PNG, optionally scaled down (`-I`), inline in Markdown, adjustable threshold for black (`--image-threshold`), gray tones as a pattern of dots (`--dither`, finer with `--dither=fine` in high resolution); higher than the tape: error, `-f` clips (also text that does not fit) | PNG | PNG (`pt-label-printer`, alpha channel) |
| Drawings | from SVG path data (`--draw-svg-path`), lines or filled; texts, images and drawings on top of each other, in black or cut out in white (`--overlay`), or below each other (`--below`) | no | no |
| Codes | QR codes | no | 1D barcodes (`pt-barcode-label`) |
| Marks, spacing | cut mark, middle mark, vertical line or bar (`--vline`), white on black (`--invert`), frame in nine styles (`--frame`), up to the edges of the tape (`--full-width`), padding in mm or px, margin in mm or px, the same or different at both ends (`--margin`, `--feed` in dots), margin at the top and bottom edge (`--vmargin`) | cut mark, padding in px, margin in dots (`--feed`) | fold marks (flag), separators (patch panel) |
| Several labels | series of numbers (`--sequence`), one per row of a table (`--data`, TSV), `--copies`, `--cut-every`, `--multi-label` with `-C` (cut between labels in one print), `-8`/`--chain`, `-A`/`--auto-cut` (alias `--precut`), `--halfcut` (models with a half cutter in their Brother reference, e.g. PT-P750W, PT-P900, PT-E560BT); `--compensate-cut` replaces the raster line that the PT-P710BT loses with automatic cutting | `--copies`, `--cut-every`, `--chain`, `--precut`, `--halfcut` (printers with a half cutter) | `--copies`, one label per text argument |
| High resolution | `-H`/`--high-resolution` (alias `--hires`): 2× along the tape, the label keeps its length; models with high resolution in their Brother reference | `--hires` (2× along the tape, the image must be twice as long) | no |
| Raster compression | opt-in `--compress` (PackBits, `Z` for empty lines; PT-P710BT, PT-P750W), otherwise uncompressed PackBits runs as `ptouch-print` | uncompressed PackBits runs | always (PackBits, `Z` for empty lines) |
| Mirror printing | `--mirror` (along the tape, for every output) | no | no |
| Without printer | PNG (`-w`), preview (`-P`, also alone; from cut to cut with margins, blank tape, scales, tape used and font sizes), `--info` | PNG (`--writepng`), `--info` | PNG (`-s`), preview (`-P`) |
| Configuration | file (`config.toml`), `--no-<switch>`, also with the short option (`--no-8`); the effective values with their source (`--show-config`) | no | environment variable `PT_FONT_FILE` |
| Fonts | system fonts; Roboto, Roboto Mono, the KaTeX fonts (formulas) and Noto fonts for symbols and emoji missing in the chosen font built in, or fonts of your choice for them (`--symbol-fonts`); search in the built-in symbols (`--list-symbols`); list of the available fonts with their scripts, groups and weights, with filters (`--list-fonts`, with `-P` as a picture by group); ligatures, also the optional ones (`--ligatures all`) | system fonts (gd) | font file (Pillow) |
| Build dependencies | Rust from Fedora 45 (`cargo`), no `-devel` packages | CMake, C compiler, `libusb1-devel`, `gd-devel`, `gettext` | `pip install -e .`; PyBluez from git with BlueZ headers (`libbluetooth-dev`) |
| Runtime dependencies | glibc; `bluez` for Bluetooth, `cups-client` for `-L` | libusb, libgd | Python, Pillow, pypng, packbits, pyusb, PyBluez, python-barcode |
| Installation | RPM (COPR), `.deb`, tarball (x86_64, aarch64), Windows ZIP, macOS tarball (arm64), Homebrew (finished program or from source); `scripts/build.sh --install`, `cargo install` | build from source (`compile.sh`); packaged by some distributions | `pip` from the Git repository |
| License | GPL-3.0-only | GPL-3.0 | CC BY 4.0 |

## License and credits

GPL-3.0-only, see [`LICENSE`](LICENSE). The repository follows [REUSE](https://reuse.software): source files start with an SPDX license identifier line for `GPL-3.0-only`, [`REUSE.toml`](REUSE.toml) covers the other files (fonts: Apache-2.0 and OFL-1.1, names of symbols: Unicode-3.0), and the license texts are in [`LICENSES/`](LICENSES/). `reuse lint` checks it (also in CI).

- `ptouch-print` by Dominic Radermacher, GPL-3.0.
- `pt-p710bt-label-maker` by Jason Antman and contributors, CC BY 4.0 (attribution required).
- Built-in fonts Roboto and Roboto Mono (OFL-1.1) by Google, see [`tests/fonts/`](tests/fonts/README.md).
- Built-in fonts Noto Sans Symbols, Noto Sans Symbols 2 and Noto Sans Math by the Noto project and Google (OFL-1.1, [license](tests/fonts/LICENSE-NotoSymbols.txt)), Noto Emoji by Google (OFL-1.1, [license](tests/fonts/LICENSE-NotoEmoji.txt)).
- Names and search words in [Built-in symbols](docs/symbols.md) from the Unicode Character Database and CLDR by Unicode, Inc. ([Unicode-3.0](LICENSES/Unicode-3.0.txt)).
- LaTeX formulas with [RaTeX](https://crates.io/crates/ratex-layout) (MIT) and the KaTeX fonts (OFL-1.1, [license](tests/fonts/LICENSE-KaTeX.txt)).
- Brother "Software Developer's Manual – Raster Command Reference PT-E550W/P750W/P710BT" 1.02 as protocol reference (not redistributed).

***

# #StandWithUkraine 🇺🇦

#RussiaInvadedUkraine on 24 of February 2022, at 05:00 the armed forces of the Russian Federation attacked Ukraine. Please, stand with Ukraine, stay tuned for updates on Ukraine's official sources and channels in English and support Ukraine in its fight for freedom and democracy in Europe.
