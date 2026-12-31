#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Compares what the program does with what it did at a commit: the safety net of a refactoring.

Builds the program of the commit and that of the working tree, runs both with the same command
lines and compares exit code, stdout, stderr and the images (PNG of -w, picture of the preview)
byte by byte. The command lines are combinations of texts, layouts and options, more than the
golden images cover: every layout with every option, each with three of the texts, with --all with
every text. The results of the commit are kept, so that a second run only needs the new ones.

It never talks to a printer: every command line writes a file or a preview for a given tape width,
or only shows text; `lp` is not in the PATH and the configuration of the user is not read.

Usage: compare.py [--ref REF] [--all] [--only TEXT] [--list]
Exit code: 0 no difference, 1 differences (shown, images in target/compare/diff), 2 the comparison
itself failed.
"""

import argparse
import hashlib
import itertools
import os
import pickle
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
WORK = ROOT / "target" / "compare"
IMAGE = ROOT / "tests/golden/render/fr-img-02-scaled.png"
TIMEOUT = 20
SHOWN = 15

TEXTS = [
    ["Ab"], ["-"], [" "], ["Ag", "-n", "Third line j"], ["one two three four", "-n", "five"],
    [r"**b** `c` $x^2$"], ["Big", "-s", "20", "-n", "small"],
]
LAYOUTS = [
    [], ["--max-length", "20"], ["--fixed-length", "40"], ["-W", "--max-length", "25"],
    ["-W", "--fixed-length", "25"], ["-r"], ["-r", "--angle", "180"], ["-r", "--angle", "270"],
    ["-r", "--fixed-length", "30"], ["--rotate-repeat", "--fixed-length", "40"],
    ["--rotate-repeat", "--angle", "180", "--max-length", "40"], ["--vertical"],
    ["--vertical", "--angle", "270", "--fixed-length", "50"], ["-F", "--fixed-length", "60"],
    ["-F", "-r", "--max-length", "60"], ["-F", "-W", "--fixed-length", "80"],
    ["-m"], ["--latex"], ["-m", "--latex", "-r"],
]
OPTIONS = [
    [], ["-H"], ["-a", "c", "--valign", "t"], ["-a", "r", "--valign", "b"], ["--vbox", "cap"],
    ["--vbox", "font", "-f"], ["--vbox", "measure"], ["--tight-lines"],
    ["--line-distribution", "evenly"], ["--line-distribution", "stack"], ["--line-spacing", "0.7"],
    ["--line-spacing", "0.7", "-f"], ["-s", "40"], ["-s", "40", "-f"], ["--vmargin", "1:2"],
    ["--invert", "--frame=round"], ["--full-width", "--mirror"],
    ["--min-font-size", "6", "--max-font-size", "9"], ["--font", "auto:bold", "--direction", "rtl"],
]
# print commands next to each other, order-dependent settings, series
LABELS = [
    ["-I", "img.png", "Text"], ["-i", "img.png", "-f"], ["-I", "img.png", "--dither"],
    ["-Q", "https://example.org", "Text"], ["Text", "-Q", "x", "--invert"], ["-Q", "x", "--frame"],
    ["A", "-c", "B", "-p", "3", "C", "--vline"], ["A", "-M"], ["A", "--margin", "3:10"],
    ["--draw-viewbox", "0 0 10 10", "--draw-svg-path", "M0 0L10 10", "A"],
    ["--multi-label", "A", "-a", "c", "B", "-C", "--frame", "C", "D", "--no-frame", "E"],
    ["--multi-label", "A", "--invert", "-p", "2", "-Q", "x", "--no-invert", "-Q", "y"],
    ["--multi-label", "--vmargin", "2", "A", "--vmargin", "0", "B", "--frame=double", "-Q", "x"],
    ["--multi-label", "A", "--overlay", "-c", "B", "--overlay=white", "-Q", "x", "C"],
    ["--multi-label", "--frame", "A", "--overlay", "-Q", "x", "--overlay", "-c", "-p", "1", "B"],
    ["-a", "r", "--draw-svg-path", "M0 0L20 10", "--overlay", "A", "--overlay=white", "-Q", "x"],
    ["-I", "img.png", "--below", "Text", "B"], ["--frame", "--vmargin", "1", "A", "--below=30%", "B g"],
    ["-a", "l", "--row-gap", "1", "--invert", "A", "--below=4", "Text", "--below", "--vline"],
    ["--sequence", "8:11", "Port {n}"], ["--sequence", "8:11", "-Q", "{n}", "-C", "{n}"],
    ["--data", "data.tsv", r"{name}\n{ip}"], ["--data", "data.tsv", "-r", "{name}", "-C", "{ip}"],
    ["-s", "20", r"\u260E → 🔋"], ["--font", "none such", "A"], ["--symbol-fonts", "auto", "☎"],
    ["--font", "auto:fat", "A"], ["-m", "--code-font", "auto:bold", "a `b`"],
    ["-m", r"# T\n---\nx ![](img.png) y"], ["--latex", r"$\frac{a}{b}$ $\sqrt{x}$ x"],
    ["--measure-extra", "Å", "--vbox", "measure", "a"], ["-t", "a", "-n", "b", "-a", "c"],
    ["--config", "c.toml", "A"], ["--config", "bad.toml", "A"], ["--show-config", "-v"],
    ["--config", "c.toml", "--show-config", "-v", "-s", "8,5", "-a", "r"],
]
WRONG = [
    ["--vertical", "-r", "A"], ["-r", "--rotate-repeat", "A"], ["-W", "A"], ["-F", "A"],
    ["--angle", "90", "A"], ["--angle", "45", "A"], ["--fixed-length", "9", "--max-length", "9", "A"],
    ["--fixed-length", "0", "A"], ["--copies", "0", "A"], ["--copies", "4294967296", "A"],
    ["--timeout", "x", "A"], ["--lp-dpi", "9", "A"], ["--margin", "1", "A"], ["-p", "0", "A"],
    ["-q", "-v", "A"], ["-q", "--debug", "A"], ["-C", "A", "-C", "B"], ["A", "-a", "l", "-a", "r"],
    ["--sequence", "1:3", "A"], ["--sequence", "1:3", "{x}"], ["--tape-width", "13", "A"],
    ["--require-tape", "12", "A"], ["--nonsense"], ["--model", "PT-X", "A"], ["-i", "missing.png"],
    ["--overlay", "A"], ["A", "--overlay"], ["A", "--below"], ["A", "--below=99", "B"], ["--font-margin", "2", "A"], [r"\ud800"],
]
TEXT_ONLY = [
    ["--help"], ["--usage"], ["--list-supported"], ["--list-supported", "-v"], ["--list-symbols"],
    ["--list-symbols", "arrow", "-v"], ["--list-symbols", "nosuchword"], ["--list-supported", "-q", "-v"],
    ["--list-ports"], ["--show-config", "--no-config"],
]
FILES = {
    "c.toml": 'font-size = 12\nalign = "center"\nmargin = [3, 5]\ndither = "fine"\nangle = -90\n'
              'markdown = true\nvmargin = "1:2"\nframe = "round"\ncopies = 3\n',
    "bad.toml": 'line-spacing = 9\n',
    "data.tsv": "name\tip\nalpha\t10.0.0.1\nlonger name\t10.0.0.2\n",
}
# the picture of the preview goes into the directory of the run instead of a window
VIEWER = '#!/bin/sh\n/bin/cp "$1" "$COMPARE_DIR/part" && /bin/mv "$COMPARE_DIR/part" "$COMPARE_DIR/preview.png"\n'


def cases(every_text):
    """Every command line, each once."""
    tape, png = ["--tape-width", "12"], ["-w", "out.png"]
    lines = [tape + png + layout + option + ["-t", *text]
             for (at, layout), (by, option), (which, text) in itertools.product(
                 enumerate(LAYOUTS), enumerate(OPTIONS), enumerate(TEXTS))
             if every_text or (which - at - by) % len(TEXTS) in (0, 2, 4)]
    several = LABELS + WRONG
    lines += [tape + png + label for label in several]
    lines += [tape + png + ["-H"] + label for label in LABELS]
    lines += [["--tape-width", "24"] + png + layout + ["-t", *text]
              for text, layout in itertools.product(TEXTS, LAYOUTS)]
    lines += [["--model", "PT-P900W", "--tape-width", "36"] + png + option + ["Ab"] for option in OPTIONS]
    lines += [["--force-tape-width", width] + png + option + ["Ab"]
              for width, option in itertools.product(["76", "100"], OPTIONS)]
    lines += [tape + ["-P"] + label for label in LABELS]
    lines += [tape + ["-P"] + layout + option + ["-t", "Ab", "-n", "c"] for layout, option in
              itertools.product(LAYOUTS, [[], ["-H"], ["--copies", "3", "--cut-every", "2"], ["-s", "40", "-f"]])]
    lines += TEXT_ONLY
    return list(dict.fromkeys(map(tuple, lines)))


def check_harmless(line):
    """No command line may reach a printer."""
    harmless = list(line) in TEXT_ONLY or "--tape-width" in line or "--force-tape-width" in line
    if not harmless or {"-U", "-B", "-L", "--lp", "--usb", "--info"} & set(line):
        sys.exit(f"compare.py: could reach a printer: {shlex.join(line)}")


def cargo(directory, target):
    """The program built from `directory`."""
    environment = {**os.environ, "CARGO_PROFILE_DEV_DEBUG": "0", "CARGO_INCREMENTAL": "0"}
    command = ["cargo", "build", "--quiet", "--locked", "-p", "pt-print", "--target-dir", str(target)]
    if subprocess.run(command, cwd=directory, env=environment, check=False).returncode != 0:
        print(f"compare.py: cargo build failed in {directory}", file=sys.stderr)
        sys.exit(2)
    return target / "debug" / "pt-print"


def reference(ref):
    """The program of the commit `ref`, built once per commit."""
    commit = subprocess.run(["git", "rev-parse", "--verify", f"{ref}^{{commit}}"], cwd=ROOT,
                            stdout=subprocess.PIPE, text=True, check=False).stdout.strip()
    if not commit:
        sys.exit(2)
    kept, stamp = WORK / "reference", WORK / "commit"
    if kept.exists() and stamp.exists() and stamp.read_text() == commit:
        return kept, commit
    source = WORK / "source"
    shutil.rmtree(source, ignore_errors=True)
    source.mkdir(parents=True)
    archive = subprocess.run(["git", "archive", commit], cwd=ROOT, stdout=subprocess.PIPE, check=True)
    # -m: new times, otherwise cargo takes the files of another commit for unchanged
    subprocess.run(["tar", "-x", "-m", "-C", str(source)], input=archive.stdout, check=True)
    shutil.copy2(cargo(source, WORK / "build"), kept)
    stamp.write_text(commit)
    return kept, commit


def run(program, line, empty_path):
    """Everything the program gives for a command line."""
    with tempfile.TemporaryDirectory(prefix="pt-print-compare-") as name:
        directory = Path(name)
        for file, text in FILES.items():
            (directory / file).write_text(text, encoding="utf-8")
        shutil.copy(IMAGE, directory / "img.png")
        (directory / "tmp").mkdir()
        given = {path.name for path in directory.iterdir()}
        environment = {"HOME": name, "XDG_CONFIG_HOME": name, "PATH": str(empty_path), "LANG": "C.UTF-8",
                       "TMPDIR": str(directory / "tmp"), "DISPLAY": ":0", "COMPARE_DIR": name}
        try:
            done = subprocess.run([program, *line], cwd=directory, env=environment, timeout=TIMEOUT,
                                  stdin=subprocess.DEVNULL, capture_output=True, check=False)
        except subprocess.TimeoutExpired:
            return {"exit code": f"no end after {TIMEOUT} s".encode()}
        if "-P" in line and done.returncode == 0:
            # the viewer runs on its own; without a label there is no picture
            end = time.monotonic() + (10 if b"length: " in done.stdout else 0)
            while not (directory / "preview.png").exists() and time.monotonic() < end:
                time.sleep(0.01)
        result = {"exit code": str(done.returncode).encode()}
        for stream in ("stdout", "stderr"):
            result[stream] = getattr(done, stream).replace(name.encode(), b"<dir>")
        for path in sorted(directory.iterdir()):
            if path.name not in given:
                result[path.name] = path.read_bytes()
        return result


def run_all(program, lines, viewer, kept=None):
    """The results of all command lines; those in the file `kept` are not run again."""
    results = pickle.loads(kept.read_bytes()) if kept and kept.exists() else {}
    missing = [line for line in lines if line not in results]
    with ThreadPoolExecutor(max_workers=max(2, (os.cpu_count() or 4) // 2)) as pool:
        results |= zip(missing, pool.map(lambda line: run(program, line, viewer), missing))
    if kept and missing:
        kept.write_bytes(pickle.dumps(results))
    return results


def show(number, line, old, new):
    """A difference; the images are stored to look at them."""
    print(f"\n[{number}] pt-print {shlex.join(line)}")
    for part in sorted(old.keys() | new.keys()):
        before, after = old.get(part), new.get(part)
        if before == after:
            continue
        if part.endswith(".png"):
            for kind, image in (("old", before), ("new", after)):
                if image is not None:
                    (WORK / "diff" / f"{number}-{kind}-{part}").write_bytes(image)
            print(f"  {part}: " + ("only before" if after is None else "only now" if before is None else
                                   f"differs, see target/compare/diff/{number}-*-{part}"))
        else:
            for kind, text in (("-", before), ("+", after)):
                for row in (text or b"").decode(errors="replace").splitlines()[:6]:
                    print(f"  {part} {kind} {row[:200]}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--ref", default="HEAD", help="commit to compare with (default HEAD)")
    parser.add_argument("--all", action="store_true", help="every layout and option with every text")
    parser.add_argument("--only", metavar="TEXT", help="only command lines that contain TEXT")
    parser.add_argument("--list", action="store_true", help="only show the command lines")
    args = parser.parse_args()

    lines = [line for line in cases(args.all) if not args.only or args.only in shlex.join(line)]
    for line in lines:
        check_harmless(line)
    if args.list:
        print("\n".join(map(shlex.join, lines)))
        return 0

    WORK.mkdir(parents=True, exist_ok=True)
    before, commit = reference(args.ref)
    after = WORK / "current"
    shutil.copy2(cargo(ROOT, WORK / "build-current"), after)
    shutil.rmtree(WORK / "diff", ignore_errors=True)
    (WORK / "diff").mkdir()
    viewer = WORK / "bin"
    viewer.mkdir(exist_ok=True)
    (viewer / "xdg-open").write_text(VIEWER)
    (viewer / "xdg-open").chmod(0o755)

    script = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()[:8]
    kept = WORK / f"results-{commit[:12]}-{script}"
    for outdated in set(WORK.glob("results-*")) - {kept}:
        outdated.unlink()
    old, new = run_all(before, lines, viewer, kept), run_all(after, lines, viewer)
    results = [(line, old[line], new[line]) for line in lines]
    different = [(at, *result) for at, result in enumerate(results, 1) if result[1] != result[2]]
    for difference in different[:SHOWN]:
        show(*difference)
    if len(different) > SHOWN:
        print(f"\n… and {len(different) - SHOWN} more")
    images = sum(name.endswith(".png") for _, _, result in results for name in result)
    failed = sum(result["exit code"] != b"0" for _, _, result in results)
    print(f"\n{len(lines)} command lines, {images} images, {failed} with an error, compared with "
          f"{commit[:9]}: {len(different) or 'no'} different")
    return 1 if different else 0


if __name__ == "__main__":
    sys.exit(main())
