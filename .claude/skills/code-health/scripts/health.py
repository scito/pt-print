#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Counts the patterns of the design rules (docs/code-style.md, "Design") in the production code.

Compares every number with baseline.json next to the skill: a number above the baseline is a new
violation, a number below it is progress. Reads only files, changes nothing except the baseline
with --update-baseline, and never talks to a printer.

Usage: health.py [--clippy] [--list METRIC] [--update-baseline]
Exit code: 0 nothing got worse, 1 a number grew, 2 the check itself failed.
"""

import argparse
import json
import os
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
BASELINE = Path(__file__).resolve().parents[1] / "baseline.json"
WORK = ROOT / "target" / "code-health"

# Test doubles and test modules in files of their own.
TEST_FILE = re.compile(r"(^|/)(testing|mock|tests|\w+_tests)\.rs$")
MAX_FILE_LINES = 800
LIMITS = {
    "too-many-lines-threshold": 60,
    "too-many-arguments-threshold": 5,
    "cognitive-complexity-threshold": 15,
}
LINTS = ["too_many_lines", "too_many_arguments", "cognitive_complexity"]

# metric: (rule, what it counts, pattern, path filter)
ANY = r""
PATTERNS = {
    "option merge by hand": (
        "D1", "`args.x.or(config.x)` instead of one merge of all options",
        r"\.or\(config\.", ANY),
    "clamped conversion": (
        "D2", "a value outside the range of the type silently becomes 1",
        r"try_from\([^;]*\)\s*\.unwrap_or\(1\)", ANY),
    "silent fallback": (
        "D3", "`_ =>` with a text value: look whether a new variant would go unnoticed",
        r"^\s*_ => \"", ANY),
    "force by hand": (
        "D7", "own `if !force` instead of the shared helper",
        r"!(\w+\.)*force\b", ANY),
    "result from events": (
        "D6", "result read back from the event list",
        r"mem::take\(context\.events\)|\b(chosen_size|size_since|drop_size_events)\(", r"-render/"),
    "inch literal": (
        "D9", "own conversion between mm and px",
        r"\b(25\.4|2540)\b", ANY),
    "pixel loop": (
        "D10", "copy of a bitmap pixel by pixel outside bitmap.rs",
        r"filter\(\|&x\| [\w.]+\.get\(|if \w+\.get\(\w+, [\w +]+\)", r"-render/src/(?!bitmap\.rs)"),
    "protocol byte": (
        "D11", "command byte outside pt-print-protocol",
        r"(?<!\[char\])\b0x[0-9A-Fa-f]{2}\b", r"crates/(pt-print|pt-print-core)/"),
    "cast allowed": (
        "D9", "`allow(clippy::cast_…)`: rounding belongs into one helper",
        r"clippy::cast_", ANY),
    "zero as empty": (
        "D16", "a value of zeros stands for \"no ink\", \"not given\" or \"unknown\"",
        r"[!=]= \w+::default\(\)|\bwidth(\(\))? == 0\b", ANY),
    "size lint allowed": (
        "D13", "`allow` for the size or the type of a function",
        r"clippy::(too_many_lines|too_many_arguments|type_complexity|cognitive_complexity)", ANY),
}


def production(text):
    """(line number, line) without comments and without items behind `#[cfg(test)]`."""
    lines = text.splitlines()
    index = 0
    while index < len(lines):
        line = lines[index]
        code = line.strip()
        if re.match(r"#\[cfg\((test|any\(test|feature = \"testing\")", code):
            # rustfmt ends the item with a line of the same indentation: `}` or `…;`
            indent = line[: len(line) - len(line.lstrip())]
            index += 1
            while index < len(lines):
                end = lines[index].startswith(indent) and not lines[index][len(indent):][:1].isspace()
                if end and re.search(r"(^\s*\}[;,]?|;|\{\})$", lines[index]):
                    break
                index += 1
        elif code and not code.startswith("//"):
            yield index + 1, line
        index += 1


def sources():
    """Production lines of every crate by path."""
    files = {}
    for path in sorted((ROOT / "crates").glob("*/src/**/*.rs")):
        name = path.relative_to(ROOT).as_posix()
        if not TEST_FILE.search(name):
            files[name] = list(production(path.read_text(encoding="utf-8")))
    return files


def option_names(files):
    """The names in the table of the options, the one place that has to know them."""
    path = "crates/pt-print-core/src/options.rs"
    text = "\n".join(line for _, line in files.get(path, []))
    names = set(re.findall(r"^\s+\w+ \"([a-z][a-z0-9-]+)\" [A-Z]\w+\b", text, re.MULTILINE))
    if not names:
        sys.exit(f"health.py: no option names found in {path}: adapt option_names()")
    return names


def count(files):
    """Every metric with its hits as `path:line: text`."""
    hits = {name: [] for name in PATTERNS}
    for path, lines in files.items():
        for name, (_, _, pattern, where) in PATTERNS.items():
            if re.search(where, path):
                hits[name] += [
                    f"{path}:{number}: {line.strip()}"
                    for number, line in lines if re.search(pattern, line)
                ]
    names = option_names(files)
    hits["option"] = sorted(names)
    hits["option name literal"] = [
        f"{path}:{number}: \"{name}\""
        for path, lines in files.items() for number, line in lines
        for name in re.findall(r"\"([a-z][a-z0-9-]+)\"", line) if name in names
    ]
    hits["long file"] = [
        f"{path}: {len(lines)} lines" for path, lines in files.items() if len(lines) > MAX_FILE_LINES
    ]
    return hits


def stale_docs():
    """Mentions that the specification has overtaken. Only named documents are read, not docs/*."""
    spec = (ROOT / "docs/specification.md").read_text(encoding="utf-8")
    rules = {int(n): text for n, text in re.findall(r"^\| V(\d+) \| (.*)$", spec, re.M)}
    dropped = {n for n, text in rules.items() if text.startswith("dropped")}
    hits = []
    for path in sorted((ROOT / "crates").glob("*/src/**/*.rs")):
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            if re.match(r"\s*//", line) and not re.search(r"dropped|no V\d", line):
                gone = [n for n in map(int, re.findall(r"\bV(\d+)\b", line)) if n in dropped]
                if gone:
                    names = ", ".join(f"V{n}" for n in gone)
                    hits.append(f"{path.relative_to(ROOT)}:{number}: {names} dropped")
    status = {}
    for name in ("AGENTS.md", "docs/architecture.md"):
        text = (ROOT / name).read_text(encoding="utf-8")
        found = re.search(r"M1\W+M(\d+)\W+(?:are )?implemented", text)
        if found:
            status[name] = found.group(1)
        for number, line in enumerate(text.splitlines(), 1):
            for last in map(int, re.findall(r"V1–V(\d+)", line)):
                if last < max(rules, default=0):
                    hits.append(f"{name}:{number}: V1–V{last}, the last rule is V{max(rules)}")
    if len(set(status.values())) > 1:
        hits.append("milestones differ: " + ", ".join(f"{k} M{v}" for k, v in status.items()))
    return hits


def clippy():
    """Functions above LIMITS; own target directory, so that the normal build stays cached."""
    conf = WORK / "conf"
    conf.mkdir(parents=True, exist_ok=True)
    text = (ROOT / "clippy.toml").read_text(encoding="utf-8")
    (conf / "clippy.toml").write_text(
        text + "".join(f"{key} = {value}\n" for key, value in LIMITS.items()), encoding="utf-8")
    command = ["cargo", "clippy", "--workspace", "--all-features", "--message-format", "json",
               "--target-dir", str(WORK / "build"), "--"]
    command += [arg for lint in LINTS for arg in ("--force-warn", f"clippy::{lint}")]
    run = subprocess.run(command, cwd=ROOT, env={**os.environ, "CLIPPY_CONF_DIR": str(conf)},
                         stdout=subprocess.PIPE, text=True, check=False)
    if run.returncode != 0:
        sys.exit("health.py: cargo clippy failed")
    hits = {f"clippy {lint}": set() for lint in LINTS}
    for line in run.stdout.splitlines():
        message = json.loads(line).get("message") or {}
        name = f"clippy {((message.get('code') or {}).get('code') or '').removeprefix('clippy::')}"
        if name in hits:
            span = message["spans"][0]
            hits[name].add(f"{span['file_name']}:{span['line_start']}: {message['message']}")
    return {name: sorted(found) for name, found in hits.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--clippy", action="store_true", help="also size and complexity of functions")
    parser.add_argument("--list", metavar="METRIC", help="show the hits of one metric")
    parser.add_argument("--update-baseline", action="store_true", help="store the numbers of today")
    args = parser.parse_args()

    files = sources()
    hits = count(files)
    hits["stale documentation"] = stale_docs()
    if args.clippy or (args.list or "").startswith("clippy"):
        hits |= clippy()
    if args.list:
        if args.list not in hits:
            sys.exit(f"health.py: unknown metric '{args.list}', one of: {', '.join(hits)}")
        print("\n".join(hits[args.list]))
        return 0

    old = json.loads(BASELINE.read_text(encoding="utf-8")) if BASELINE.exists() else {}
    rules = {name: entry[0] for name, entry in PATTERNS.items()}
    rules |= {"option name literal": "D1", "long file": "D13", "stale documentation": "D14"}
    print(f"{'rule':<5}{'metric':<30}{'base':>6}{'now':>6}")
    worse = []
    options = len(hits.pop("option"))
    numbers = {name: len(found) for name, found in hits.items()}
    # per option: a new option alone does not make the number worse
    numbers["option name literal"] = round(numbers["option name literal"] / options, 1)
    for name, now in numbers.items():
        before = old.get(name)
        note = ""
        if before is not None and now != before:
            note = "WORSE" if now > before else "better"
        if note == "WORSE":
            worse.append(name)
        base = "-" if before is None else before
        print(f"{rules.get(name, 'D13'):<5}{name:<30}{base:>6}{now:>6}  {note}".rstrip())

    literals = Counter(hit.rsplit('"', 2)[1] for hit in hits["option name literal"])
    print("\nmost repeated option names: "
          + ", ".join(f"{name} {n}" for name, n in literals.most_common(8)))
    print(f"options: {options}, option name literal: average per option")
    print(f"production lines: {sum(map(len, files.values()))} in {len(files)} files")

    if args.update_baseline:
        BASELINE.write_text(json.dumps(old | numbers, indent=2) + "\n", encoding="utf-8")
        print(f"baseline stored: {BASELINE.relative_to(ROOT)}")
        return 0
    if worse:
        print("\nworse than the baseline: " + ", ".join(worse) + " (--list '<metric>' shows the hits)")
    return 1 if worse else 0


if __name__ == "__main__":
    sys.exit(main())
