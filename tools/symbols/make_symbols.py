#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Makes data/symbols.tsv, the characters of docs/symbols.md with groups, names and search words
(NFR-07, Q-220). Only needed for a new version of Unicode, CLDR or the embedded fonts; then run
UPDATE_GOLDEN=1 cargo test -p pt-print --test symbols

Usage: tools/symbols/make_symbols.py <emoji-test.txt> <annotations/en.xml>

emoji-test.txt: https://unicode.org/Public/<version>/emoji/emoji-test.txt
annotations/en.xml: common/annotations/en.xml of CLDR (Fedora: cldr-emoji-annotation)
Needs fontTools.
"""

import re
import sys
import unicodedata
import xml.etree.ElementTree as ElementTree
from pathlib import Path

from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parents[2]
FONTS = ["Roboto-Regular", "NotoSansSymbols2-Regular", "NotoSansMath-Regular",
         "NotoSansSymbols-Regular", "NotoEmoji"]

# in the order of the page: first what labels need most
MARKS, ARROWS, SHAPES, MATH, PUNCTUATION, TECHNICAL = (
    "Check marks and crosses", "Arrows", "Shapes and stars", "Mathematics and units", "Punctuation and currency",
    "Technology and keys")
MISC, DINGBATS, PICTOGRAPHS = "Miscellaneous symbols", "Dingbats", "More pictographs"
GROUPS = [MARKS, ARROWS, SHAPES, MATH, PUNCTUATION, TECHNICAL, "Signs", "Objects", MISC, DINGBATS,
          PICTOGRAPHS, "Travel and places", "Activities", "Animals and nature", "Food and drink",
          "Smileys and emotion", "People and body"]
EMOJI_GROUPS = {"Symbols": "Signs", "Flags": "Signs", "Travel & Places": "Travel and places",
                "Animals & Nature": "Animals and nature", "Food & Drink": "Food and drink",
                "Smileys & Emotion": "Smileys and emotion", "People & Body": "People and body"}
EMOJI_SUBGROUPS = {"arrow": ARROWS, "geometric": SHAPES, "math": MATH,
                   "punctuation": PUNCTUATION, "currency": PUNCTUATION}
MARKS_CHARACTERS = "☐☑☒✓✔✅✕✖✗✘❌❎"
# Miscellaneous Technical without the characters of APL, bracket parts and chemistry
TECHNICAL_CHARACTERS = "⌀⌁⌂⌃⌄⌅⌆⌐⌑⌒⌓⌕⌖⌗⌘⌙⌚⌜⌝⌞⌟⌤⌥⌦⌧⌫⌬⌭⌮⌯⌰⌱⌲⌳⌴⌵⌶⍽⎀⎃⎄⎅⎆⎇⎈⎉⎊⎋⎌⎍⎎⎓⎔⎖⎗⎘⎙⎚⏎⏏⏚⏛⏢⏣⏤⏥⏦⏧⏴⏵⏶⏷⏻⏼⏽⏾⏿⭘∿"
GREEK = "αβγδεζηθικλμνξοπρςστυφχψωΓΔΘΛΞΠΣΦΨΩ"


def emoji(path):
    """Single characters of emoji-test.txt: character -> (group, position)."""
    found, group, subgroup = {}, "", ""
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        if match := re.match(r"# (sub)?group: (.*)", line):
            if match[1]:
                subgroup = match[2]
            else:
                group = match[2]
        elif match := re.match(r"([0-9A-F ]+?)\s*;", line):
            points = [int(p, 16) for p in match[1].split() if p != "FE0F"]
            # skin tones and hair ("Component") are no symbols of their own
            if len(points) == 1 and points[0] > 0x7F and group != "Component":
                name = EMOJI_SUBGROUPS.get(subgroup, EMOJI_GROUPS.get(group, group))
                found.setdefault(chr(points[0]), (name, len(found)))
    for character in MARKS_CHARACTERS:
        if character in found:
            found[character] = (MARKS, found[character][1])
    return found


def annotations(path):
    """Character -> (name, search words) of CLDR."""
    names, words = {}, {}
    for entry in ElementTree.parse(path).iter("annotation"):
        character = entry.get("cp").replace("\ufe0f", "")
        if entry.get("type") == "tts":
            names[character] = entry.text.strip()
        else:
            words[character] = [word.strip() for word in entry.text.split("|")]
    return names, words


def group_of(character):
    """Group of a character that is no emoji; None: not on the page."""
    point = ord(character)
    if character in MARKS_CHARACTERS:
        return MARKS
    if character in TECHNICAL_CHARACTERS:
        return TECHNICAL
    if 0x2190 <= point <= 0x21FF or point == 0x2794 or 0x2798 <= point <= 0x27BE:
        return ARROWS
    if 0x25A0 <= point <= 0x25FF:
        return SHAPES
    if 0x2600 <= point <= 0x26FF:
        return MISC
    if 0x2700 <= point <= 0x27BF:
        return DINGBATS
    if 0x1F300 <= point <= 0x1F64F or 0x1F680 <= point <= 0x1F6FF:
        return PICTOGRAPHS
    if character in GREEK or unicodedata.category(character) in ("Sm", "No"):
        return MATH
    if character in "°µ′″‴℃℉Ω℮№":
        return MATH
    return PUNCTUATION


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    emojis = emoji(sys.argv[1])
    names, words = annotations(sys.argv[2])
    available = set()
    for font in FONTS:
        available |= set(map(chr, TTFont(ROOT / f"tests/fonts/{font}.ttf").getBestCmap()))
    ranges = [(0x2190, 0x21FF), (0x25A0, 0x27BF), (0x1F300, 0x1F64F), (0x1F680, 0x1F6FF)]
    characters = {chr(p) for first, last in ranges for p in range(first, last + 1)}
    characters |= set(TECHNICAL_CHARACTERS) | set(GREEK) | set("℃℉Ω℮№²³¹¼½¾⅓⅔⅛₀₁₂₃₄")
    characters |= {c for c in words if len(c) == 1 and ord(c) > 0x7F}
    characters = {c for c in characters
                  if c not in emojis and unicodedata.category(c)[0] in "SNPL"
                  and not 0x1F3FB <= ord(c) <= 0x1F3FF and not 0x1F9B0 <= ord(c) <= 0x1F9B3}
    entries = [(GROUPS.index(group), 1, position, c)
               for c, (group, position) in emojis.items()]
    entries += [(GROUPS.index(group_of(c)), 0, ord(c), c) for c in characters]

    # REUSE-IgnoreStart
    lines = ["# SPDX-FileCopyrightText: 1991-2025 Unicode, Inc.",
             "# SPDX-License-Identifier: Unicode-3.0",
             "# Generated by tools/symbols/make_symbols.py from Unicode 17.0 and CLDR.",
             "# character<TAB>name<TAB>search words, separated by commas"]
    # REUSE-IgnoreEnd
    current, count = None, 0
    for group, _, _, character in sorted(entries):
        if character not in available:
            continue
        if group != current:
            lines.append(f"## {GROUPS[group]}")
            current = group
        name = names.get(character) or unicodedata.name(character).lower()
        extra = [w for w in words.get(character, []) if w.lower() != name.lower()]
        lines.append(f"{character}\t{name}\t{', '.join(extra)}")
        count += 1
    (ROOT / "data/symbols.tsv").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{count} characters")


if __name__ == "__main__":
    main()
