<!-- Generated from data/symbols.tsv by crates/pt-print/tests/symbols.rs, do not edit. -->
# Built-in symbols

2338 symbols and emoji that `pt-print` prints without an installed font. The pictures show them as they print with the default font; the lines below them have the same symbols in the same order, to copy. They work with every font, but one that has a symbol itself prints its own. More symbols are built in, e.g. for mathematics, games and Braille.

To find a symbol, open the names of a group and search the page (Ctrl+F), e.g. for `water` or `tool`, or let `pt-print --list-symbols water` find it. The code works in every shell:

```sh
pt-print '🔋 Battery'
pt-print '\u{1F50B} Battery'
```

Flags are written with the two letters of their country code as regional indicators, e.g. 🇨🇭 as `\u{1F1E8}\u{1F1ED}`.

- [Check marks and crosses](#check-marks-and-crosses) (12)
- [Arrows](#arrows) (163)
- [Shapes and stars](#shapes-and-stars) (122)
- [Mathematics and units](#mathematics-and-units) (171)
- [Punctuation and currency](#punctuation-and-currency) (59)
- [Technology and keys](#technology-and-keys) (77)
- [Signs](#signs) (141)
- [Objects](#objects) (261)
- [Miscellaneous symbols](#miscellaneous-symbols) (171)
- [Dingbats](#dingbats) (117)
- [More pictographs](#more-pictographs) (144)
- [Travel and places](#travel-and-places) (218)
- [Activities](#activities) (85)
- [Animals and nature](#animals-and-nature) (153)
- [Food and drink](#food-and-drink) (128)
- [Smileys and emotion](#smileys-and-emotion) (160)
- [People and body](#people-and-body) (156)

## Check marks and crosses

![Check marks and crosses](symbols/check-marks-and-crosses.png)

```text
☐ ☒ ✓ ✕ ✗ ✘ ✖ ✅ ☑ ✔ ❌ ❎
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| ☐ | `\u2610` | ballot box |  |
| ☒ | `\u2612` | ballot box with x |  |
| ✓ | `\u2713` | check mark |  |
| ✕ | `\u2715` | multiplication x |  |
| ✗ | `\u2717` | ballot x |  |
| ✘ | `\u2718` | heavy ballot x |  |
| ✖ | `\u2716` | multiply | ×, cancel, multiplication, sign, x |
| ✅ | `\u2705` | check mark button | ✓, button, check, checked, checkmark, complete, completed, done, fixed, mark, tick |
| ☑ | `\u2611` | check box with check | ✓, ballot, box, check, checked, done, off, tick |
| ✔ | `\u2714` | check mark | ✓, check, checked, checkmark, done, heavy, mark, tick |
| ❌ | `\u274C` | cross mark | ×, cancel, cross, mark, multiplication, multiply, x |
| ❎ | `\u274E` | cross mark button | ×, button, cross, mark, multiplication, multiply, square, x |

</details>

## Arrows

![Arrows](symbols/arrows.png)

```text
← ↑ → ↓ ↚ ↛ ↜ ↝ ↞ ↟ ↠ ↡ ↢ ↣ ↤ ↥
↦ ↧ ↨ ↫ ↬ ↭ ↮ ↯ ↰ ↱ ↲ ↳ ↴ ↵ ↶ ↷
↸ ↹ ↺ ↻ ↼ ↽ ↾ ↿ ⇀ ⇁ ⇂ ⇃ ⇄ ⇅ ⇆ ⇇
⇈ ⇉ ⇊ ⇋ ⇌ ⇍ ⇎ ⇏ ⇐ ⇑ ⇒ ⇓ ⇔ ⇕ ⇖ ⇗
⇘ ⇙ ⇚ ⇛ ⇜ ⇝ ⇞ ⇟ ⇠ ⇡ ⇢ ⇣ ⇤ ⇥ ⇦ ⇧
⇨ ⇩ ⇪ ⇫ ⇬ ⇭ ⇮ ⇯ ⇰ ⇱ ⇲ ⇳ ⇴ ⇵ ⇶ ⇷
⇸ ⇹ ⇺ ⇻ ⇼ ⇽ ⇾ ⇿ ➔ ➘ ➙ ➚ ➛ ➜ ➝ ➞
➟ ➠ ➢ ➣ ➤ ➥ ➦ ➧ ➨ ➩ ➪ ➫ ➬ ➭ ➮ ➯
➱ ➲ ➳ ➴ ➵ ➶ ➷ ➸ ➹ ➺ ➻ ➼ ➽ ➾ ⬆ ↗
➡ ↘ ⬇ ↙ ⬅ ↖ ↕ ↔ ↩ ↪ ⤴ ⤵ 🔃 🔄 🔙 🔚
🔛 🔜 🔝
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| ← | `\u2190` | left-pointing arrow | arrow, left, left-pointing |
| ↑ | `\u2191` | up-pointing arrow | arrow, up, up-pointing |
| → | `\u2192` | right-pointing arrow | arrow, right, right-pointing |
| ↓ | `\u2193` | down-pointing arrow | arrow, down, down-pointing |
| ↚ | `\u219A` | leftwards arrow stroke | arrow, leftwards, stroke |
| ↛ | `\u219B` | rightwards arrow stroke | arrow, rightwards, stroke |
| ↜ | `\u219C` | leftwards wave arrow | arrow, leftwards, wave |
| ↝ | `\u219D` | rightwards wave arrow | arrow, rightwards, wave |
| ↞ | `\u219E` | leftwards two headed arrow | arrow, headed, leftwards, two |
| ↟ | `\u219F` | upwards two headed arrow | arrow, headed, two, upwards |
| ↠ | `\u21A0` | rightwards two headed arrow | arrow, headed, rightwards, two |
| ↡ | `\u21A1` | downwards two headed arrow | arrow, downwards, headed, two |
| ↢ | `\u21A2` | leftwards arrow tail | arrow, leftwards, tail |
| ↣ | `\u21A3` | rightwards arrow tail | arrow, rightwards, tail |
| ↤ | `\u21A4` | leftwards arrow from bar | arrow, bar, from, leftwards |
| ↥ | `\u21A5` | upwards arrow from bar | arrow, bar, from, upwards |
| ↦ | `\u21A6` | rightwards arrow from bar | arrow, bar, from, rightwards |
| ↧ | `\u21A7` | downwards arrow from bar | arrow, bar, downwards, from |
| ↨ | `\u21A8` | up down arrow with base | arrow, base, down, up, with |
| ↫ | `\u21AB` | leftwards arrow loop | arrow, leftwards, loop |
| ↬ | `\u21AC` | rightwards arrow loop | arrow, loop, rightwards |
| ↭ | `\u21AD` | left right wave arrow | arrow, left, right, wave |
| ↮ | `\u21AE` | left right arrow stroke | arrow, left, right, stroke |
| ↯ | `\u21AF` | downwards zigzag arrow | arrow, downwards, zigzag |
| ↰ | `\u21B0` | upwards arrow tip leftwards | arrow, leftwards, tip, upwards |
| ↱ | `\u21B1` | upwards arrow tip rightwards | arrow, rightwards, tip, upwards |
| ↲ | `\u21B2` | downwards arrow tip leftwards | arrow, downwards, leftwards, tip |
| ↳ | `\u21B3` | downwards arrow tip rightwards | arrow, downwards, rightwards, tip |
| ↴ | `\u21B4` | rightwards arrow corner downwards | arrow, corner, downwards, rightwards |
| ↵ | `\u21B5` | downwards arrow corner leftwards | arrow, corner, downwards, leftwards |
| ↶ | `\u21B6` | anticlockwise top semicircle arrow | anticlockwise, arrow, semicircle, top |
| ↷ | `\u21B7` | clockwise top semicircle arrow | arrow, clockwise, semicircle, top |
| ↸ | `\u21B8` | north west arrow long bar | arrow, bar, long, north, west |
| ↹ | `\u21B9` | leftwards over rightwards arrow bars | arrow, bar, bars, leftwards, over, rightwards |
| ↺ | `\u21BA` | anticlockwise open circle arrow | anticlockwise, arrow, circle, open |
| ↻ | `\u21BB` | clockwise open circle arrow | arrow, circle, clockwise, open |
| ↼ | `\u21BC` | leftwards harpoon barb upwards | barb, harpoon, leftwards, upwards |
| ↽ | `\u21BD` | leftwards harpoon barb downwards | barb, downwards, harpoon, leftwards |
| ↾ | `\u21BE` | upwards harpoon barb rightwards | barb, harpoon, rightwards, upwards |
| ↿ | `\u21BF` | upwards harpoon barb leftwards | barb, harpoon, leftwards, upwards |
| ⇀ | `\u21C0` | rightwards harpoon barb upwards | barb, harpoon, rightwards, upwards |
| ⇁ | `\u21C1` | rightwards harpoon barb downwards | barb, downwards, harpoon, rightwards |
| ⇂ | `\u21C2` | downwards harpoon barb rightwards | barb, downwards, harpoon, rightwards |
| ⇃ | `\u21C3` | downwards harpoon barb leftwards | barb, downwards, harpoon, leftwards |
| ⇄ | `\u21C4` | rightwards arrow over leftwards arrow | arrow, leftwards, over, rightwards |
| ⇅ | `\u21C5` | up-pointing and down-pointing arrows | and, arrow, arrows, down, down-pointing, up, up-pointing |
| ⇆ | `\u21C6` | left-pointing over right-pointing arrows | arrow, arrows, left, left-pointing, over, right, right-pointing |
| ⇇ | `\u21C7` | leftwards paired arrows | arrows, leftwards, paired |
| ⇈ | `\u21C8` | upwards paired arrows | arrows, paired, upwards |
| ⇉ | `\u21C9` | rightwards paired arrows | arrows, paired, rightwards |
| ⇊ | `\u21CA` | downwards paired arrows | arrows, downwards, paired |
| ⇋ | `\u21CB` | leftwards harpoon over rightwards harpoon | harpoon, leftwards, over, rightwards |
| ⇌ | `\u21CC` | rightwards harpoon over leftwards harpoon | harpoon, leftwards, over, rightwards |
| ⇍ | `\u21CD` | leftwards double arrow stroke | arrow, double, leftwards, stroke |
| ⇎ | `\u21CE` | left right double arrow stroke | arrow, double, left, right, stroke |
| ⇏ | `\u21CF` | rightwards double arrow stroke | arrow, double, rightwards, stroke |
| ⇐ | `\u21D0` | leftwards double arrow | arrow, double, leftwards |
| ⇑ | `\u21D1` | upwards double arrow | arrow, double, upwards |
| ⇒ | `\u21D2` | rightwards double arrow | arrow, double, rightwards |
| ⇓ | `\u21D3` | downwards double arrow | arrow, double, downwards |
| ⇔ | `\u21D4` | left right double arrow | arrow, double, left, right |
| ⇕ | `\u21D5` | up down double arrow |  |
| ⇖ | `\u21D6` | north west double arrow | arrow, double, north, west |
| ⇗ | `\u21D7` | north east double arrow | arrow, double, east, north |
| ⇘ | `\u21D8` | south east double arrow | arrow, double, east, south |
| ⇙ | `\u21D9` | south west double arrow | arrow, double, south, west |
| ⇚ | `\u21DA` | leftwards triple arrow | arrow, leftwards, triple |
| ⇛ | `\u21DB` | rightwards triple arrow | arrow, rightwards, triple |
| ⇜ | `\u21DC` | leftwards squiggle arrow | arrow, leftwards, squiggle |
| ⇝ | `\u21DD` | rightwards squiggle arrow | arrow, rightwards, squiggle |
| ⇞ | `\u21DE` | upwards arrow double stroke | arrow, double, stroke, upwards |
| ⇟ | `\u21DF` | downwards arrow double stroke | arrow, double, downwards, stroke |
| ⇠ | `\u21E0` | leftwards dashed arrow | arrow, dashed, leftwards |
| ⇡ | `\u21E1` | upwards dashed arrow | arrow, dashed, upwards |
| ⇢ | `\u21E2` | rightwards dashed arrow | arrow, dashed, rightwards |
| ⇣ | `\u21E3` | downwards dashed arrow | arrow, dashed, downwards |
| ⇤ | `\u21E4` | leftwards arrow bar | arrow, bar, leftwards |
| ⇥ | `\u21E5` | rightwards arrow bar | arrow, bar, rightwards |
| ⇦ | `\u21E6` | leftwards hollow arrow | arrow, hollow, leftwards |
| ⇧ | `\u21E7` | upwards hollow arrow | arrow, hollow, upwards |
| ⇨ | `\u21E8` | rightwards hollow arrow | arrow, hollow, rightwards |
| ⇩ | `\u21E9` | downwards hollow arrow | arrow, downwards, hollow |
| ⇪ | `\u21EA` | upwards hollow arrow from bar | arrow, bar, from, hollow, upwards |
| ⇫ | `\u21EB` | upwards white arrow on pedestal |  |
| ⇬ | `\u21EC` | upwards white arrow on pedestal with horizontal bar |  |
| ⇭ | `\u21ED` | upwards white arrow on pedestal with vertical bar |  |
| ⇮ | `\u21EE` | upwards white double arrow |  |
| ⇯ | `\u21EF` | upwards white double arrow on pedestal |  |
| ⇰ | `\u21F0` | rightwards white arrow from wall |  |
| ⇱ | `\u21F1` | north west arrow to corner |  |
| ⇲ | `\u21F2` | south east arrow to corner |  |
| ⇳ | `\u21F3` | up down white arrow |  |
| ⇴ | `\u21F4` | right arrow with small circle |  |
| ⇵ | `\u21F5` | downwards arrow leftwards upwards arrow | arrow, downwards, leftwards, upwards |
| ⇶ | `\u21F6` | three rightwards arrows |  |
| ⇷ | `\u21F7` | leftwards arrow with vertical stroke |  |
| ⇸ | `\u21F8` | rightwards arrow with vertical stroke |  |
| ⇹ | `\u21F9` | left right arrow with vertical stroke |  |
| ⇺ | `\u21FA` | leftwards arrow with double vertical stroke |  |
| ⇻ | `\u21FB` | rightwards arrow with double vertical stroke |  |
| ⇼ | `\u21FC` | left right arrow with double vertical stroke |  |
| ⇽ | `\u21FD` | leftwards open-headed arrow |  |
| ⇾ | `\u21FE` | rightwards open-headed arrow |  |
| ⇿ | `\u21FF` | left right open-headed arrow |  |
| ➔ | `\u2794` | heavy wide-headed rightwards arrow |  |
| ➘ | `\u2798` | heavy south east arrow |  |
| ➙ | `\u2799` | heavy rightwards arrow |  |
| ➚ | `\u279A` | heavy north east arrow |  |
| ➛ | `\u279B` | drafting point rightwards arrow |  |
| ➜ | `\u279C` | heavy round-tipped rightwards arrow |  |
| ➝ | `\u279D` | triangle-headed rightwards arrow |  |
| ➞ | `\u279E` | heavy triangle-headed rightwards arrow |  |
| ➟ | `\u279F` | dashed triangle-headed rightwards arrow |  |
| ➠ | `\u27A0` | heavy dashed triangle-headed rightwards arrow |  |
| ➢ | `\u27A2` | three-d top-lighted rightwards arrowhead |  |
| ➣ | `\u27A3` | three-d bottom-lighted rightwards arrowhead |  |
| ➤ | `\u27A4` | black rightwards arrowhead |  |
| ➥ | `\u27A5` | heavy black curved downwards and rightwards arrow |  |
| ➦ | `\u27A6` | heavy black curved upwards and rightwards arrow |  |
| ➧ | `\u27A7` | squat black rightwards arrow |  |
| ➨ | `\u27A8` | heavy concave-pointed black rightwards arrow |  |
| ➩ | `\u27A9` | right-shaded white rightwards arrow |  |
| ➪ | `\u27AA` | left-shaded white rightwards arrow |  |
| ➫ | `\u27AB` | back-tilted shadowed white rightwards arrow |  |
| ➬ | `\u27AC` | front-tilted shadowed white rightwards arrow |  |
| ➭ | `\u27AD` | heavy lower right-shadowed white rightwards arrow |  |
| ➮ | `\u27AE` | heavy upper right-shadowed white rightwards arrow |  |
| ➯ | `\u27AF` | notched lower right-shadowed white rightwards arrow |  |
| ➱ | `\u27B1` | notched upper right-shadowed white rightwards arrow |  |
| ➲ | `\u27B2` | circled heavy white rightwards arrow |  |
| ➳ | `\u27B3` | white-feathered rightwards arrow |  |
| ➴ | `\u27B4` | black-feathered south east arrow |  |
| ➵ | `\u27B5` | black-feathered rightwards arrow |  |
| ➶ | `\u27B6` | black-feathered north east arrow |  |
| ➷ | `\u27B7` | heavy black-feathered south east arrow |  |
| ➸ | `\u27B8` | heavy black-feathered rightwards arrow |  |
| ➹ | `\u27B9` | heavy black-feathered north east arrow |  |
| ➺ | `\u27BA` | teardrop-barbed rightwards arrow |  |
| ➻ | `\u27BB` | heavy teardrop-shanked rightwards arrow |  |
| ➼ | `\u27BC` | wedge-tailed rightwards arrow |  |
| ➽ | `\u27BD` | heavy wedge-tailed rightwards arrow |  |
| ➾ | `\u27BE` | open-outlined rightwards arrow |  |
| ⬆ | `\u2B06` | up arrow | arrow, cardinal, direction, north, up |
| ↗ | `\u2197` | up-right arrow | arrow, direction, intercardinal, northeast, up-right |
| ➡ | `\u27A1` | right arrow | arrow, cardinal, direction, east, right |
| ↘ | `\u2198` | down-right arrow | arrow, direction, down-right, intercardinal, southeast |
| ⬇ | `\u2B07` | down arrow | arrow, cardinal, direction, down, south |
| ↙ | `\u2199` | down-left arrow | arrow, direction, down-left, intercardinal, southwest |
| ⬅ | `\u2B05` | left arrow | arrow, cardinal, direction, left, west |
| ↖ | `\u2196` | up-left arrow | arrow, direction, intercardinal, northwest, up-left |
| ↕ | `\u2195` | up-down arrow | arrow, up-down |
| ↔ | `\u2194` | left-right arrow | arrow, left-right |
| ↩ | `\u21A9` | right arrow curving left | arrow, curving, left, right |
| ↪ | `\u21AA` | left arrow curving right | arrow, curving, left, right |
| ⤴ | `\u2934` | right arrow curving up | arrow, curving, right, up |
| ⤵ | `\u2935` | right arrow curving down | arrow, curving, down, right |
| 🔃 | `\u{1F503}` | clockwise vertical arrows | arrow, arrows, clockwise, refresh, reload, vertical |
| 🔄 | `\u{1F504}` | counterclockwise arrows button | again, anticlockwise, arrow, arrows, button, counterclockwise, deja, refresh, rewindershins, vu |
| 🔙 | `\u{1F519}` | BACK arrow | arrow, BACK |
| 🔚 | `\u{1F51A}` | END arrow | arrow, END |
| 🔛 | `\u{1F51B}` | ON! arrow | arrow, mark, ON! |
| 🔜 | `\u{1F51C}` | SOON arrow | arrow, brb, omw, SOON |
| 🔝 | `\u{1F51D}` | TOP arrow | arrow, homie, TOP, up |

</details>

## Shapes and stars

![Shapes and stars](symbols/shapes-and-stars.png)

```text
■ □ ▢ ▣ ▤ ▥ ▦ ▧ ▨ ▩ ▬ ▭ ▮ ▯ ▰ ▱
▲ △ ▴ ▵ ▷ ▸ ▹ ► ▻ ▼ ▽ ▾ ▿ ◁ ◂ ◃
◄ ◅ ◆ ◇ ◈ ◉ ◊ ○ ◌ ◍ ◎ ● ◐ ◑ ◒ ◓
◔ ◕ ◖ ◗ ◘ ◙ ◚ ◛ ◜ ◝ ◞ ◟ ◠ ◡ ◢ ◣
◤ ◥ ◦ ◧ ◨ ◩ ◪ ◫ ◬ ◭ ◮ ◯ ◰ ◱ ◲ ◳
◴ ◵ ◶ ◷ ◸ ◹ ◺ ◿ 🔴 🟠 🟡 🟢 🔵 🟣 🟤 ⚫
⚪ 🟥 🟧 🟨 🟩 🟦 🟪 🟫 ⬛ ⬜ ◼ ◻ ◾ ◽ ▪ ▫
🔶 🔷 🔸 🔹 🔺 🔻 💠 🔘 🔳 🔲
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| ■ | `\u25A0` | filled square | filled, square |
| □ | `\u25A1` | hollow square | hollow, square |
| ▢ | `\u25A2` | hollow square with rounded corners | corners, hollow, rounded, square, with |
| ▣ | `\u25A3` | hollow square containing filled square | containing, filled, hollow, square |
| ▤ | `\u25A4` | square with horizontal fill | fill, horizontal, square, with |
| ▥ | `\u25A5` | square with vertical fill | fill, square, vertical, with |
| ▦ | `\u25A6` | square orthogonal crosshatch fill | crosshatch, fill, orthogonal, square |
| ▧ | `\u25A7` | square upper left lower right fill | fill, left, lower, right, square, upper |
| ▨ | `\u25A8` | square upper right lower left fill | fill, left, lower, right, square, upper |
| ▩ | `\u25A9` | square diagonal crosshatch fill | crosshatch, diagonal, fill, square |
| ▬ | `\u25AC` | filled rectangle | filled, rectangle |
| ▭ | `\u25AD` | hollow rectangle | hollow, rectangle |
| ▮ | `\u25AE` | filled vertical rectangle | filled, rectangle, vertical |
| ▯ | `\u25AF` | white vertical rectangle |  |
| ▰ | `\u25B0` | filled parallelogram | filled, parallelogram |
| ▱ | `\u25B1` | white parallelogram |  |
| ▲ | `\u25B2` | filled up-pointing triangle | arrow, filled, triangle, up, up-pointing |
| △ | `\u25B3` | hollow up-pointing triangle | hollow, triangle, up-pointing |
| ▴ | `\u25B4` | filled up-pointing small triangle | filled, small, triangle, up-pointing |
| ▵ | `\u25B5` | hollow up-pointing small triangle | hollow, small, triangle, up-pointing |
| ▷ | `\u25B7` | hollow right-pointing triangle | hollow, right-pointing, triangle |
| ▸ | `\u25B8` | filled right-pointing small triangle | filled, right-pointing, small, triangle |
| ▹ | `\u25B9` | hollow right-pointing small triangle | hollow, right-pointing, small, triangle |
| ► | `\u25BA` | filled right-pointing pointer | filled, pointer, right-pointing |
| ▻ | `\u25BB` | hollow right-pointing pointer | hollow, pointer, right-pointing |
| ▼ | `\u25BC` | filled down-pointing triangle | arrow, down, down-pointing, filled, triangle |
| ▽ | `\u25BD` | hollow down-pointing triangle | down-pointing, hollow, triangle |
| ▾ | `\u25BE` | filled down-pointing small triangle | down-pointing, filled, small, triangle |
| ▿ | `\u25BF` | hollow down-pointing small triangle | down-pointing, hollow, small, triangle |
| ◁ | `\u25C1` | hollow left-pointing triangle | hollow, left-pointing, triangle |
| ◂ | `\u25C2` | filled left-pointing small triangle | filled, left-pointing, small, triangle |
| ◃ | `\u25C3` | hollow left-pointing small triangle | hollow, left-pointing, small, triangle |
| ◄ | `\u25C4` | filled left-pointing pointer | filled, left-pointing, pointer |
| ◅ | `\u25C5` | hollow left-pointing pointer | hollow, left-pointing, pointer |
| ◆ | `\u25C6` | filled diamond | diamond, filled |
| ◇ | `\u25C7` | hollow diamond | diamond, hollow |
| ◈ | `\u25C8` | hollow diamond containing filled diamond | containing, diamond, filled, hollow |
| ◉ | `\u25C9` | hollow circle containing filled circle | cicles, circle, circled, concentric, containing, dot, filled, fisheye, hollow, ward |
| ◊ | `\u25CA` | lozenge | diamond, rhombus |
| ○ | `\u25CB` | hollow circle | circle, hollow, ring |
| ◌ | `\u25CC` | dotted circle | circle, dotted |
| ◍ | `\u25CD` | circle with vertical fill | circle, fill, vertical, with |
| ◎ | `\u25CE` | concentric circles | circle, circles, concentric, double, target |
| ● | `\u25CF` | filled circle | circle, filled |
| ◐ | `\u25D0` | circle left half filled | circle, filled, half, left |
| ◑ | `\u25D1` | circle right half filled | circle, filled, half, right |
| ◒ | `\u25D2` | circle lower half filled | circle, filled, half, lower |
| ◓ | `\u25D3` | circle upper half filled | circle, filled, half, upper |
| ◔ | `\u25D4` | circle upper right quadrant filled | circle, filled, quadrant, right, upper |
| ◕ | `\u25D5` | circle all but upper left quadrant filled | all, but, circle, filled, left, quadrant, upper |
| ◖ | `\u25D6` | left half filled circle | circle, filled, half, left |
| ◗ | `\u25D7` | right half filled circle | circle, filled, half, right |
| ◘ | `\u25D8` | inverse bullet | bullet, inverse |
| ◙ | `\u25D9` | filled square containing hollow circle | circle, containing, filled, hollow, inverse, square |
| ◚ | `\u25DA` | upper half inverse white circle |  |
| ◛ | `\u25DB` | lower half inverse white circle |  |
| ◜ | `\u25DC` | upper left quadrant circular arc | arc, circular, left, quadrant, upper |
| ◝ | `\u25DD` | upper right quadrant circular arc | arc, circular, quadrant, right, upper |
| ◞ | `\u25DE` | lower right quadrant circular arc | arc, circular, lower, quadrant, right |
| ◟ | `\u25DF` | lower left quadrant circular arc | arc, circular, left, lower, quadrant |
| ◠ | `\u25E0` | upper half circle | circle, half, upper |
| ◡ | `\u25E1` | lower half circle | circle, half, lower |
| ◢ | `\u25E2` | filled lower right triangle | filled, lower, right, triangle |
| ◣ | `\u25E3` | filled lower left triangle | filled, left, lower, triangle |
| ◤ | `\u25E4` | filled upper left triangle | filled, left, triangle, upper |
| ◥ | `\u25E5` | filled upper right triangle | filled, right, triangle, upper |
| ◦ | `\u25E6` | hollow bullet | bullet, hollow |
| ◧ | `\u25E7` | square with left half black |  |
| ◨ | `\u25E8` | square with right half black |  |
| ◩ | `\u25E9` | square with upper left diagonal half black |  |
| ◪ | `\u25EA` | square with lower right diagonal half black |  |
| ◫ | `\u25EB` | white square with vertical bisecting line |  |
| ◬ | `\u25EC` | white up-pointing triangle with dot |  |
| ◭ | `\u25ED` | up-pointing triangle with left half black |  |
| ◮ | `\u25EE` | up-pointing triangle with right half black |  |
| ◯ | `\u25EF` | large hollow circle | circle, hollow, large, ring |
| ◰ | `\u25F0` | white square with upper left quadrant |  |
| ◱ | `\u25F1` | white square with lower left quadrant |  |
| ◲ | `\u25F2` | white square with lower right quadrant |  |
| ◳ | `\u25F3` | hollow square upper right quadrant | hollow, quadrant, right, square, upper |
| ◴ | `\u25F4` | white circle with upper left quadrant |  |
| ◵ | `\u25F5` | white circle with lower left quadrant |  |
| ◶ | `\u25F6` | white circle with lower right quadrant |  |
| ◷ | `\u25F7` | hollow circle with upper right quadrant | circle, hollow, quadrant, right, upper, with |
| ◸ | `\u25F8` | upper left triangle |  |
| ◹ | `\u25F9` | upper right triangle |  |
| ◺ | `\u25FA` | lower left triangle |  |
| ◿ | `\u25FF` | lower right triangle | lower, right, triangle |
| 🔴 | `\u{1F534}` | red circle | circle, geometric, red |
| 🟠 | `\u{1F7E0}` | orange circle | circle, orange |
| 🟡 | `\u{1F7E1}` | yellow circle | circle, yellow |
| 🟢 | `\u{1F7E2}` | green circle | circle, green |
| 🔵 | `\u{1F535}` | blue circle | blue, circle, geometric |
| 🟣 | `\u{1F7E3}` | purple circle | circle, purple |
| 🟤 | `\u{1F7E4}` | brown circle | brown, circle |
| ⚫ | `\u26AB` | black circle | black, circle, geometric |
| ⚪ | `\u26AA` | white circle | circle, geometric, white |
| 🟥 | `\u{1F7E5}` | red square | card, penalty, red, square |
| 🟧 | `\u{1F7E7}` | orange square | orange, square |
| 🟨 | `\u{1F7E8}` | yellow square | card, penalty, square, yellow |
| 🟩 | `\u{1F7E9}` | green square | green, square |
| 🟦 | `\u{1F7E6}` | blue square | blue, square |
| 🟪 | `\u{1F7EA}` | purple square | purple, square |
| 🟫 | `\u{1F7EB}` | brown square | brown, square |
| ⬛ | `\u2B1B` | black large square | black, geometric, large, square |
| ⬜ | `\u2B1C` | white large square | geometric, large, square, white |
| ◼ | `\u25FC` | black medium square | black, geometric, medium, square |
| ◻ | `\u25FB` | white medium square | geometric, medium, square, white |
| ◾ | `\u25FE` | black medium-small square | black, geometric, medium-small, square |
| ◽ | `\u25FD` | white medium-small square | geometric, medium-small, square, white |
| ▪ | `\u25AA` | black small square | black, geometric, small, square |
| ▫ | `\u25AB` | white small square | geometric, small, square, white |
| 🔶 | `\u{1F536}` | large orange diamond | diamond, geometric, large, orange |
| 🔷 | `\u{1F537}` | large blue diamond | blue, diamond, geometric, large |
| 🔸 | `\u{1F538}` | small orange diamond | diamond, geometric, orange, small |
| 🔹 | `\u{1F539}` | small blue diamond | blue, diamond, geometric, small |
| 🔺 | `\u{1F53A}` | red triangle pointed up | geometric, pointed, red, triangle, up |
| 🔻 | `\u{1F53B}` | red triangle pointed down | down, geometric, pointed, red, triangle |
| 💠 | `\u{1F4A0}` | diamond with a dot | comic, diamond, dot, geometric |
| 🔘 | `\u{1F518}` | radio button | button, geometric, radio |
| 🔳 | `\u{1F533}` | white square button | button, geometric, outlined, square, white |
| 🔲 | `\u{1F532}` | black square button | black, button, geometric, square |

</details>

## Mathematics and units

![Mathematics and units](symbols/mathematics-and-units.png)

```text
¬ ° ± ² ³ µ ¹ ¼ ½ ¾ × ÷ Γ Δ Θ Λ
Ξ Π Σ Φ Ψ Ω α β γ δ ε ζ η θ ι κ
λ μ ν ξ ο π ρ ς σ τ υ φ χ ψ ω ′
″ ‴ ⁄ ⁻ ₀ ₁ ₂ ₃ ₄ ℃ ℉ № ℮ ⅓ ⅔ ⅛
∀ ∂ ∃ ∅ ∆ ∇ ∈ ∉ ∋ ∎ ∏ ∑ − ∓ ∕ ∗
∘ ∙ √ ∝ ∞ ∟ ∠ ∣ ∥ ∧ ∩ ∪ ∫ ∬ ∮ ∴
∵ ∶ ∷ ∼ ∽ ∾ ≃ ≅ ≈ ≌ ≒ ≖ ≠ ≡ ≣ ≤
≥ ≦ ≧ ≪ ≫ ≬ ≮ ≯ ≳ ≺ ≻ ⊁ ⊂ ⊃ ⊆ ⊇
⊕ ⊖ ⊗ ⊘ ⊙ ⊚ ⊛ ⊞ ⊟ ⊥ ⊮ ⊰ ⊱ ⊶ ⊹ ⊿
⋁ ⋂ ⋃ ⋅ ⋆ ⋈ ⋒ ⋘ ⋙ ⋭ ⋮ ⋯ ⋰ ⋱ ⨧ ⨯
⨼ ⩣ ⩽ ⪍ ⪚ ⪺ ➕ ➖ ➗ 🟰 ♾
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| ¬ | `\u00AC` | negation | not |
| ° | `\u00B0` | degree | hour, proof |
| ± | `\u00B1` | plus-minus |  |
| ² | `\u00B2` | superscript two | squared, superscript, two |
| ³ | `\u00B3` | superscript three | cubed, superscript, three |
| µ | `\u00B5` | micro sign | measure, micro, sign |
| ¹ | `\u00B9` | superscript one | one, superscript |
| ¼ | `\u00BC` | vulgar fraction one quarter |  |
| ½ | `\u00BD` | vulgar fraction one half |  |
| ¾ | `\u00BE` | vulgar fraction three quarters |  |
| × | `\u00D7` | multiplication sign | multiplication, multiply, sign, times |
| ÷ | `\u00F7` | division sign | divide, division, obelus, sign |
| Γ | `\u0393` | greek capital letter gamma |  |
| Δ | `\u0394` | greek capital letter delta |  |
| Θ | `\u0398` | greek capital letter theta |  |
| Λ | `\u039B` | greek capital letter lamda |  |
| Ξ | `\u039E` | greek capital letter xi |  |
| Π | `\u03A0` | greek capital letter pi |  |
| Σ | `\u03A3` | greek capital letter sigma |  |
| Φ | `\u03A6` | greek capital letter phi |  |
| Ψ | `\u03A8` | greek capital letter psi |  |
| Ω | `\u03A9` | greek capital letter omega |  |
| α | `\u03B1` | greek small letter alpha |  |
| β | `\u03B2` | greek small letter beta |  |
| γ | `\u03B3` | greek small letter gamma |  |
| δ | `\u03B4` | greek small letter delta |  |
| ε | `\u03B5` | greek small letter epsilon |  |
| ζ | `\u03B6` | greek small letter zeta |  |
| η | `\u03B7` | greek small letter eta |  |
| θ | `\u03B8` | greek small letter theta |  |
| ι | `\u03B9` | greek small letter iota |  |
| κ | `\u03BA` | greek small letter kappa |  |
| λ | `\u03BB` | greek small letter lamda |  |
| μ | `\u03BC` | greek small letter mu |  |
| ν | `\u03BD` | greek small letter nu |  |
| ξ | `\u03BE` | greek small letter xi |  |
| ο | `\u03BF` | greek small letter omicron |  |
| π | `\u03C0` | greek small letter pi |  |
| ρ | `\u03C1` | greek small letter rho |  |
| ς | `\u03C2` | greek small letter final sigma |  |
| σ | `\u03C3` | greek small letter sigma |  |
| τ | `\u03C4` | greek small letter tau |  |
| υ | `\u03C5` | greek small letter upsilon |  |
| φ | `\u03C6` | greek small letter phi |  |
| χ | `\u03C7` | greek small letter chi |  |
| ψ | `\u03C8` | greek small letter psi |  |
| ω | `\u03C9` | greek small letter omega |  |
| ′ | `\u2032` | prime |  |
| ″ | `\u2033` | double prime | double, prime |
| ‴ | `\u2034` | triple prime | prime, triple |
| ⁄ | `\u2044` | fraction slash | fraction, slash, stroke, virgule |
| ⁻ | `\u207B` | superscript minus | minus, superscript |
| ₀ | `\u2080` | subscript zero |  |
| ₁ | `\u2081` | subscript one |  |
| ₂ | `\u2082` | subscript two |  |
| ₃ | `\u2083` | subscript three |  |
| ₄ | `\u2084` | subscript four |  |
| ℃ | `\u2103` | degree celsius |  |
| ℉ | `\u2109` | degree fahrenheit |  |
| № | `\u2116` | numero sign |  |
| ℮ | `\u212E` | estimated symbol |  |
| ⅓ | `\u2153` | vulgar fraction one third |  |
| ⅔ | `\u2154` | vulgar fraction two thirds |  |
| ⅛ | `\u215B` | vulgar fraction one eighth |  |
| ∀ | `\u2200` | for all | all, any, for, given, universal |
| ∂ | `\u2202` | partial differential | differential, partial |
| ∃ | `\u2203` | there exists | exists, there |
| ∅ | `\u2205` | empty set | empty, mathematics, operator, set |
| ∆ | `\u2206` | increment | triangle |
| ∇ | `\u2207` | nabla | triangle |
| ∈ | `\u2208` | element of | contains, element, membership, of, set |
| ∉ | `\u2209` | not an element | an, element, not |
| ∋ | `\u220B` | contains as member | as, contains, element, member |
| ∎ | `\u220E` | end proof | end, halmos, proof, q.e.d., qed, tombstone |
| ∏ | `\u220F` | n-ary product | logic, n-ary, product |
| ∑ | `\u2211` | n-ary summation | mathematics, n-ary, summation |
| − | `\u2212` | minus sign | minus, sign, subtract |
| ∓ | `\u2213` | minus-or-plus | plus-minus |
| ∕ | `\u2215` | division slash | division, slash, stroke, virgule |
| ∗ | `\u2217` | asterisk operator | asterisk, operator, star |
| ∘ | `\u2218` | ring operator | composition, operator, ring |
| ∙ | `\u2219` | bullet operator | bullet, operator |
| √ | `\u221A` | square root | radical, radix, root, square, surd |
| ∝ | `\u221D` | proportional | proportionality |
| ∞ | `\u221E` | infinity sign | infinity, sign |
| ∟ | `\u221F` | right angle | angle, mathematics, right |
| ∠ | `\u2220` | angle | acute |
| ∣ | `\u2223` | divides | divisor |
| ∥ | `\u2225` | parallel |  |
| ∧ | `\u2227` | logical and | ac, and, atque, logical, wedge |
| ∩ | `\u2229` | intersection | set |
| ∪ | `\u222A` | union | collection, set |
| ∫ | `\u222B` | integral | calculus |
| ∬ | `\u222C` | double integral | calculus, double, integral |
| ∮ | `\u222E` | contour integral | contour, integral |
| ∴ | `\u2234` | therefore | logic |
| ∵ | `\u2235` | because | logic |
| ∶ | `\u2236` | ratio |  |
| ∷ | `\u2237` | proportion | proportionality |
| ∼ | `\u223C` | tilde operator | operator, tilde |
| ∽ | `\u223D` | reversed tilde | reversed, tilde |
| ∾ | `\u223E` | inverted lazy s | inverted, lazy, s |
| ≃ | `\u2243` | asymptotically equal | asymptote, asymptotically, equal, mathematics |
| ≅ | `\u2245` | approximately equal | approximately, congruence, equal, equality, isomorphism, mathematics |
| ≈ | `\u2248` | almost equal | almost, approximate, approximation, equal |
| ≌ | `\u224C` | all equal | all, equal, equality, mathematics |
| ≒ | `\u2252` | approximately equal the image | approximately, equal, image, the |
| ≖ | `\u2256` | ring in equal | equal, equality, in, mathematics, ring |
| ≠ | `\u2260` | not equal | equal, inequality, inequation, not |
| ≡ | `\u2261` | identical to | exact, identical, to, triple |
| ≣ | `\u2263` | strictly equivalent | equality, equivalent, mathematics, strictly |
| ≤ | `\u2264` | less-than or equal | equal, equals, inequality, less-than, or |
| ≥ | `\u2265` | greater-than or equal | equal, equals, greater-than, inequality, or |
| ≦ | `\u2266` | less-than over equal | equal, inequality, less-than, mathematics, over |
| ≧ | `\u2267` | greater-than over equal | equal, greater-than, inequality, mathematics, over |
| ≪ | `\u226A` | much less-than | inequality, less-than, mathematics, much |
| ≫ | `\u226B` | much greater-than | greater-than, inequality, mathematics, much |
| ≬ | `\u226C` | between |  |
| ≮ | `\u226E` | not less-than | inequality, less-than, mathematics, not |
| ≯ | `\u226F` | not greater-than | greater-than, inequality, mathematics, not |
| ≳ | `\u2273` | greater-than equivalent | equivalent, greater-than, inequality, mathematics |
| ≺ | `\u227A` | precedes | mathematics, operator, set |
| ≻ | `\u227B` | succeeds | mathematics, operator, set |
| ⊁ | `\u2281` | does not succeed | does, mathematics, not, operator, set, succeed |
| ⊂ | `\u2282` | subset of | of, set, subset |
| ⊃ | `\u2283` | superset | mathematics, operator, set |
| ⊆ | `\u2286` | subset equal | equal, subset |
| ⊇ | `\u2287` | superset equal | equal, equality, mathematics, superset |
| ⊕ | `\u2295` | circled plus | circled, plus |
| ⊖ | `\u2296` | circled minus | circled, difference, erosion, minus, symmetric |
| ⊗ | `\u2297` | circled times | circled, product, tensor, times |
| ⊘ | `\u2298` | circled division slash | circled, division, division-like, mathematics, slash |
| ⊙ | `\u2299` | circled dot operator | circled, dot, operator, XNOR |
| ⊚ | `\u229A` | circled ring operator | circled, operator, ring |
| ⊛ | `\u229B` | circled asterisk operator | asterisk, circled, operator |
| ⊞ | `\u229E` | squared plus | addition-like, mathematics, plus, squared |
| ⊟ | `\u229F` | squared minus | mathematics, minus, squared, subtraction-like |
| ⊥ | `\u22A5` | up tack | eet, falsum, tack, up |
| ⊮ | `\u22AE` | does not force | does, force, not |
| ⊰ | `\u22B0` | precedes under relation | mathematics, operator, precedes, relation, set, under |
| ⊱ | `\u22B1` | succeeds under relation | mathematics, operator, relation, set, succeeds, under |
| ⊶ | `\u22B6` | original |  |
| ⊹ | `\u22B9` | hermitian conjugate matrix | conjugate, hermitian, mathematics, matrix, self-adjoint, square |
| ⊿ | `\u22BF` | right triangle | mathematics, right, right-angled, triangle |
| ⋁ | `\u22C1` | n-ary logical or | disjunction, logic, logical, n-ary, or |
| ⋂ | `\u22C2` | n-ary intersection | intersection, mathematics, n-ary, operator, set |
| ⋃ | `\u22C3` | n-ary union | mathematics, n-ary, operator, set, union |
| ⋅ | `\u22C5` | dot operator | dot, operator |
| ⋆ | `\u22C6` | star operator | operator, star |
| ⋈ | `\u22C8` | natural join | binary, bowtie, join, natural, operator |
| ⋒ | `\u22D2` | double intersection | double, intersection, mathematics, operator, set |
| ⋘ | `\u22D8` | very much less-than | inequality, less-than, mathematics, much, very |
| ⋙ | `\u22D9` | very much greater-than | greater-than, inequality, mathematics, much, very |
| ⋭ | `\u22ED` | does not contain as normal subgroup equal | as, contain, does, equal, group, mathematics, normal, not, subgroup, theory |
| ⋮ | `\u22EE` | vertical ellipsis | ellipsis, mathematics, vertical |
| ⋯ | `\u22EF` | midline horizontal ellipsis | ellipsis, horizontal, midline |
| ⋰ | `\u22F0` | up right diagonal ellipsis | diagonal, ellipsis, mathematics, right, up |
| ⋱ | `\u22F1` | down right diagonal ellipsis | diagonal, down, ellipsis, mathematics, right |
| ⨧ | `\u2A27` | plus subscript two | plus, subscript, two |
| ⨯ | `\u2A2F` | vector cross product | cross, product, vector |
| ⨼ | `\u2A3C` | interior product | interior, product |
| ⩣ | `\u2A63` | logical or double underbar | double, logical, or, underbar |
| ⩽ | `\u2A7D` | less-than slanted equal | equal, less-than, slanted |
| ⪍ | `\u2A8D` | less-than above similar equal | above, equal, less-than, similar |
| ⪚ | `\u2A9A` | double-line equal greater-than | double-line, equal, greater-than, inequality, mathematics |
| ⪺ | `\u2ABA` | succeeds above not almost equal | above, almost, equal, not, succeeds |
| ➕ | `\u2795` | plus | + |
| ➖ | `\u2796` | minus | -, −, heavy, math, sign |
| ➗ | `\u2797` | divide | ÷, division, heavy, math, sign |
| 🟰 | `\u{1F7F0}` | heavy equals sign | answer, equal, equality, equals, heavy, math, sign |
| ♾ | `\u267E` | infinity | forever, unbounded, universal |

</details>

## Punctuation and currency

![Punctuation and currency](symbols/punctuation-and-currency.png)

```text
¡ ¢ £ ¥ § ¨ « ´ ¶ · » ¿ ، ‐ – —
― ‘ ’ ‚ “ ” „ † ‡ • … ‧ ‰ ‸ ※ ‽
‾ ⁂ ₢ ₣ ₤ ₥ ₨ ₩ € ₰ ₱ ₳ ₶ ₷ ₹ ₽
₿ ℗ ‼ ⁉ ❓ ❔ ❕ ❗ 〰 💱 💲
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| ¡ | `\u00A1` | inverted exclamation mark | bang, exclamation, inverted, mark, point |
| ¢ | `\u00A2` | cent |  |
| £ | `\u00A3` | pound | currency, EGP, GBP |
| ¥ | `\u00A5` | yen | CNY, currency, JPY, yuan |
| § | `\u00A7` | section | paragraph, part, silcrow |
| ¨ | `\u00A8` | diaeresis | tréma, umlaut |
| « | `\u00AB` | left guillemet | angle, brackets, carets, chevron, guillemet, left, quote |
| ´ | `\u00B4` | acute accent | accent, acute, tone |
| ¶ | `\u00B6` | paragraph mark | alinea, mark, paragraph, paraph, pilcrow |
| · | `\u00B7` | middle dot | dot, interpunct, middle, middot |
| » | `\u00BB` | right guillemet | angle, brackets, carets, chevron, guillemet, quote, right |
| ¿ | `\u00BF` | inverted question mark | inverted, mark, question |
| ، | `\u060C` | arabic comma | arabic, comma |
| ‐ | `\u2010` | hyphen | dash |
| – | `\u2013` | en dash | dash, en |
| — | `\u2014` | em dash | dash, em |
| ― | `\u2015` | horizontal bar | bar, dash, horizontal, line |
| ‘ | `\u2018` | left apostrophe | apostrophe, left, quote, single, smart |
| ’ | `\u2019` | right apostrophe | apostrophe, quote, right, single, smart |
| ‚ | `\u201A` | low right apostrophe | apostrophe, low, quote, right |
| “ | `\u201C` | left quotation mark | double, left, mark, quotation, quote, smart |
| ” | `\u201D` | right quotation mark | double, mark, quotation, quote, right, smart |
| „ | `\u201E` | low right quotation mark | double, low, mark, quotation, quote, right, smart |
| † | `\u2020` | dagger sign | dagger, obelisk, obelus, sign |
| ‡ | `\u2021` | double dagger sign | dagger, double, obelisk, obelus, sign |
| • | `\u2022` | bullet | dot |
| … | `\u2026` | ellipsis | dots, omission |
| ‧ | `\u2027` | hyphenation point | dash, hyphen, hyphenation, point |
| ‰ | `\u2030` | per mille | mil, mille, per, permil, permille |
| ‸ | `\u2038` | caret |  |
| ※ | `\u203B` | reference mark | mark, reference |
| ‽ | `\u203D` | interrobang | interabang |
| ‾ | `\u203E` | overline | overstrike, vinculum |
| ⁂ | `\u2042` | asterism | dinkus, stars |
| ₢ | `\u20A2` | cruzeiro | BRB, currency |
| ₣ | `\u20A3` | french franc | currency, franc, french |
| ₤ | `\u20A4` | lira | currency |
| ₥ | `\u20A5` | mill | mil |
| ₨ | `\u20A8` | rupee | currency |
| ₩ | `\u20A9` | won | KPW, KRW |
| € | `\u20AC` | euro | currency, EUR |
| ₰ | `\u20B0` | german penny | currency, german, penny, pfennig |
| ₱ | `\u20B1` | peso |  |
| ₳ | `\u20B3` | austral | ARA, currency |
| ₶ | `\u20B6` | livre tournois | currency, livre, tournois |
| ₷ | `\u20B7` | spesmilo | currency |
| ₹ | `\u20B9` | indian rupee | currency, indian, rupee |
| ₽ | `\u20BD` | ruble | currency |
| ₿ | `\u20BF` | bitcoin | BTC |
| ℗ | `\u2117` | sound recording copyright | copyright, recording, sound |
| ‼ | `\u203C` | double exclamation mark | !, !!, bangbang, double, exclamation, mark, punctuation |
| ⁉ | `\u2049` | exclamation question mark | !, !?, ?, exclamation, interrobang, mark, punctuation, question |
| ❓ | `\u2753` | red question mark | ?, mark, punctuation, question, red |
| ❔ | `\u2754` | white question mark | ?, mark, outlined, punctuation, question, white |
| ❕ | `\u2755` | white exclamation mark | !, bang, exclamation, mark, outlined, punctuation, white |
| ❗ | `\u2757` | red exclamation mark | !, bang, exclamation, mark, punctuation, red |
| 〰 | `\u3030` | wavy dash | dash, punctuation, wavy |
| 💱 | `\u{1F4B1}` | currency exchange | bank, currency, exchange, money |
| 💲 | `\u{1F4B2}` | heavy dollar sign | billion, cash, charge, currency, dollar, heavy, million, money, pay, sign |

</details>

## Technology and keys

![Technology and keys](symbols/technology-and-keys.png)

```text
∿ ⌀ ⌁ ⌂ ⌃ ⌄ ⌅ ⌆ ⌐ ⌑ ⌒ ⌓ ⌕ ⌖ ⌗ ⌘
⌙ ⌜ ⌝ ⌞ ⌟ ⌤ ⌥ ⌦ ⌧ ⌫ ⌬ ⌭ ⌮ ⌯ ⌰ ⌱
⌲ ⌳ ⌴ ⌵ ⌶ ⍽ ⎀ ⎃ ⎄ ⎅ ⎆ ⎇ ⎈ ⎉ ⎊ ⎋
⎌ ⎍ ⎎ ⎓ ⎔ ⎖ ⎗ ⎘ ⎙ ⎚ ⏎ ⏚ ⏛ ⏢ ⏣ ⏤
⏥ ⏦ ⏧ ⏴ ⏵ ⏶ ⏷ ⏻ ⏼ ⏽ ⏾ ⏿ ⭘
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| ∿ | `\u223F` | sine wave |  |
| ⌀ | `\u2300` | diameter sign |  |
| ⌁ | `\u2301` | electric arrow |  |
| ⌂ | `\u2302` | house |  |
| ⌃ | `\u2303` | up arrowhead |  |
| ⌄ | `\u2304` | down arrowhead |  |
| ⌅ | `\u2305` | projective |  |
| ⌆ | `\u2306` | perspective |  |
| ⌐ | `\u2310` | reversed not sign |  |
| ⌑ | `\u2311` | square lozenge |  |
| ⌒ | `\u2312` | arc |  |
| ⌓ | `\u2313` | segment |  |
| ⌕ | `\u2315` | telephone recorder |  |
| ⌖ | `\u2316` | position indicator |  |
| ⌗ | `\u2317` | viewdata square |  |
| ⌘ | `\u2318` | place of interest sign |  |
| ⌙ | `\u2319` | turned not sign |  |
| ⌜ | `\u231C` | top left corner |  |
| ⌝ | `\u231D` | top right corner |  |
| ⌞ | `\u231E` | bottom left corner |  |
| ⌟ | `\u231F` | bottom right corner |  |
| ⌤ | `\u2324` | up arrowhead between two horizontal bars |  |
| ⌥ | `\u2325` | option key |  |
| ⌦ | `\u2326` | erase to the right |  |
| ⌧ | `\u2327` | x in a rectangle box |  |
| ⌫ | `\u232B` | erase to the left |  |
| ⌬ | `\u232C` | benzene ring |  |
| ⌭ | `\u232D` | cylindricity |  |
| ⌮ | `\u232E` | all around-profile |  |
| ⌯ | `\u232F` | symmetry |  |
| ⌰ | `\u2330` | total runout |  |
| ⌱ | `\u2331` | dimension origin |  |
| ⌲ | `\u2332` | conical taper |  |
| ⌳ | `\u2333` | slope |  |
| ⌴ | `\u2334` | counterbore |  |
| ⌵ | `\u2335` | countersink |  |
| ⌶ | `\u2336` | apl functional symbol i-beam |  |
| ⍽ | `\u237D` | shouldered open box |  |
| ⎀ | `\u2380` | insertion symbol |  |
| ⎃ | `\u2383` | emphasis symbol |  |
| ⎄ | `\u2384` | composition symbol |  |
| ⎅ | `\u2385` | white square with centre vertical line |  |
| ⎆ | `\u2386` | enter symbol |  |
| ⎇ | `\u2387` | alternative key symbol |  |
| ⎈ | `\u2388` | helm symbol |  |
| ⎉ | `\u2389` | circled horizontal bar with notch |  |
| ⎊ | `\u238A` | circled triangle down |  |
| ⎋ | `\u238B` | broken circle with northwest arrow |  |
| ⎌ | `\u238C` | undo symbol |  |
| ⎍ | `\u238D` | monostable symbol |  |
| ⎎ | `\u238E` | hysteresis symbol |  |
| ⎓ | `\u2393` | direct current symbol form two |  |
| ⎔ | `\u2394` | software-function symbol |  |
| ⎖ | `\u2396` | decimal separator key symbol |  |
| ⎗ | `\u2397` | previous page |  |
| ⎘ | `\u2398` | next page |  |
| ⎙ | `\u2399` | print screen symbol |  |
| ⎚ | `\u239A` | clear screen symbol |  |
| ⏎ | `\u23CE` | return symbol |  |
| ⏚ | `\u23DA` | earth ground |  |
| ⏛ | `\u23DB` | fuse |  |
| ⏢ | `\u23E2` | white trapezium |  |
| ⏣ | `\u23E3` | benzene ring with circle |  |
| ⏤ | `\u23E4` | straightness |  |
| ⏥ | `\u23E5` | flatness |  |
| ⏦ | `\u23E6` | ac current |  |
| ⏧ | `\u23E7` | electrical intersection |  |
| ⏴ | `\u23F4` | black medium left-pointing triangle |  |
| ⏵ | `\u23F5` | black medium right-pointing triangle |  |
| ⏶ | `\u23F6` | black medium up-pointing triangle |  |
| ⏷ | `\u23F7` | black medium down-pointing triangle |  |
| ⏻ | `\u23FB` | power symbol |  |
| ⏼ | `\u23FC` | power on-off symbol |  |
| ⏽ | `\u23FD` | power on symbol |  |
| ⏾ | `\u23FE` | power sleep symbol |  |
| ⏿ | `\u23FF` | observer eye symbol |  |
| ⭘ | `\u2B58` | heavy circle |  |

</details>

## Signs

![Signs](symbols/signs.png)

```text
🏧 🚮 🚰 ♿ 🚹 🚺 🚻 🚼 🚾 🛂 🛃 🛄 🛅 ⚠ 🚸 ⛔
🚫 🚳 🚭 🚯 🚱 🚷 📵 🔞 ☢ ☣ 🛐 ⚛ 🕉 ✡ ☸ ☯
✝ ☦ ☪ ☮ 🕎 🔯 🪯 ♈ ♉ ♊ ♋ ♌ ♍ ♎ ♏ ♐
♑ ♒ ♓ ⛎ 🔀 🔁 🔂 ▶ ⏩ ⏭ ⏯ ◀ ⏪ ⏮ 🔼 ⏫
🔽 ⏬ ⏸ ⏹ ⏺ ⏏ 🎦 🔅 🔆 📶 🛜 📳 📴 ♀ ♂ ⚧
⚕ ♻ ⚜ 🔱 📛 🔰 ⭕ ➰ ➿ 〽 ✳ ✴ ❇ © ® ™
🔟 🔠 🔡 🔢 🔣 🔤 🅰 🆎 🅱 🆑 🆒 🆓 ℹ 🆔 Ⓜ 🆕
🆖 🅾 🆗 🅿 🆘 🆙 🆚 🈁 🈂 🈷 🈶 🈯 🉐 🈹 🈚 🈲
🉑 🈸 🈴 🈳 ㊗ ㊙ 🈺 🈵 🏁 🚩 🎌 🏴 🏳
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| 🏧 | `\u{1F3E7}` | ATM sign | ATM, automated, bank, cash, money, sign, teller |
| 🚮 | `\u{1F6AE}` | litter in bin sign | bin, litter, litterbin, sign |
| 🚰 | `\u{1F6B0}` | potable water | drinking, potable, water |
| ♿ | `\u267F` | wheelchair symbol | access, handicap, symbol, wheelchair |
| 🚹 | `\u{1F6B9}` | men’s room | bathroom, lavatory, man, men’s, restroom, room, toilet, WC |
| 🚺 | `\u{1F6BA}` | women’s room | bathroom, lavatory, restroom, room, toilet, WC, woman, women’s |
| 🚻 | `\u{1F6BB}` | restroom | bathroom, lavatory, toilet, WC |
| 🚼 | `\u{1F6BC}` | baby symbol | baby, changing, symbol |
| 🚾 | `\u{1F6BE}` | water closet | bathroom, closet, lavatory, restroom, toilet, water, WC |
| 🛂 | `\u{1F6C2}` | passport control | control, passport |
| 🛃 | `\u{1F6C3}` | customs | packing |
| 🛄 | `\u{1F6C4}` | baggage claim | arrived, baggage, bags, case, checked, claim, journey, packing, plane, ready, travel, trip |
| 🛅 | `\u{1F6C5}` | left luggage | baggage, case, left, locker, luggage |
| ⚠ | `\u26A0` | warning | caution |
| 🚸 | `\u{1F6B8}` | children crossing | child, children, crossing, pedestrian, traffic |
| ⛔ | `\u26D4` | no entry | do, entry, fail, forbidden, no, not, pass, prohibited, traffic |
| 🚫 | `\u{1F6AB}` | prohibited | entry, forbidden, no, not, smoke |
| 🚳 | `\u{1F6B3}` | no bicycles | bicycle, bicycles, bike, forbidden, no, not, prohibited |
| 🚭 | `\u{1F6AD}` | no smoking | forbidden, no, not, prohibited, smoke, smoking |
| 🚯 | `\u{1F6AF}` | no littering | forbidden, litter, littering, no, not, prohibited |
| 🚱 | `\u{1F6B1}` | non-potable water | dry, non-drinking, non-potable, prohibited, water |
| 🚷 | `\u{1F6B7}` | no pedestrians | forbidden, no, not, pedestrian, pedestrians, prohibited |
| 📵 | `\u{1F4F5}` | no mobile phones | cell, forbidden, mobile, no, not, phone, phones, prohibited, telephone |
| 🔞 | `\u{1F51E}` | no one under eighteen | 18, age, eighteen, forbidden, no, not, one, prohibited, restriction, underage |
| ☢ | `\u2622` | radioactive | sign |
| ☣ | `\u2623` | biohazard | sign |
| 🛐 | `\u{1F6D0}` | place of worship | place, pray, religion, worship |
| ⚛ | `\u269B` | atom symbol | atheist, atom, symbol |
| 🕉 | `\u{1F549}` | om | Hindu, religion |
| ✡ | `\u2721` | star of David | David, Jew, Jewish, judaism, religion, star |
| ☸ | `\u2638` | wheel of dharma | Buddhist, dharma, religion, wheel |
| ☯ | `\u262F` | yin yang | difficult, lives, religion, tao, taoist, total, yang, yin, yinyang |
| ✝ | `\u271D` | latin cross | christ, Christian, cross, latin, religion |
| ☦ | `\u2626` | orthodox cross | Christian, cross, orthodox, religion |
| ☪ | `\u262A` | star and crescent | crescent, islam, Muslim, ramadan, religion, star |
| ☮ | `\u262E` | peace symbol | healing, peace, peaceful, symbol |
| 🕎 | `\u{1F54E}` | menorah | candelabrum, candlestick, hanukkah, jewish, judaism, religion |
| 🔯 | `\u{1F52F}` | dotted six-pointed star | dotted, fortune, jewish, judaism, six-pointed, star |
| 🪯 | `\u{1FAAF}` | khanda | Deg, Fateh, Khalsa, religion, Sikh, Sikhism, Tegh |
| ♈ | `\u2648` | Aries | horoscope, ram, zodiac |
| ♉ | `\u2649` | Taurus | bull, horoscope, ox, zodiac |
| ♊ | `\u264A` | Gemini | horoscope, twins, zodiac |
| ♋ | `\u264B` | Cancer | crab, horoscope, zodiac |
| ♌ | `\u264C` | Leo | horoscope, lion, zodiac |
| ♍ | `\u264D` | Virgo | horoscope, zodiac |
| ♎ | `\u264E` | Libra | balance, horoscope, justice, scales, zodiac |
| ♏ | `\u264F` | Scorpio | horoscope, scorpion, Scorpius, zodiac |
| ♐ | `\u2650` | Sagittarius | archer, horoscope, zodiac |
| ♑ | `\u2651` | Capricorn | goat, horoscope, zodiac |
| ♒ | `\u2652` | Aquarius | bearer, horoscope, water, zodiac |
| ♓ | `\u2653` | Pisces | fish, horoscope, zodiac |
| ⛎ | `\u26CE` | Ophiuchus | bearer, serpent, snake, zodiac |
| 🔀 | `\u{1F500}` | shuffle tracks button | arrow, button, crossed, shuffle, tracks |
| 🔁 | `\u{1F501}` | repeat button | arrow, button, clockwise, repeat |
| 🔂 | `\u{1F502}` | repeat single button | arrow, button, clockwise, once, repeat, single |
| ▶ | `\u25B6` | play button | arrow, button, play, right, triangle |
| ⏩ | `\u23E9` | fast-forward button | arrow, button, double, fast, fast-forward, forward |
| ⏭ | `\u23ED` | next track button | arrow, button, next, scene, track, triangle |
| ⏯ | `\u23EF` | play or pause button | arrow, button, pause, play, right, triangle |
| ◀ | `\u25C0` | reverse button | arrow, button, left, reverse, triangle |
| ⏪ | `\u23EA` | fast reverse button | arrow, button, double, fast, reverse, rewind |
| ⏮ | `\u23EE` | last track button | arrow, button, last, previous, scene, track, triangle |
| 🔼 | `\u{1F53C}` | upwards button | arrow, button, red, up, upwards |
| ⏫ | `\u23EB` | fast up button | arrow, button, double, fast, up |
| 🔽 | `\u{1F53D}` | downwards button | arrow, button, down, downwards, red |
| ⏬ | `\u23EC` | fast down button | arrow, button, double, down, fast |
| ⏸ | `\u23F8` | pause button | bar, button, double, pause, vertical |
| ⏹ | `\u23F9` | stop button | button, square, stop |
| ⏺ | `\u23FA` | record button | button, circle, record |
| ⏏ | `\u23CF` | eject button | button, eject |
| 🎦 | `\u{1F3A6}` | cinema | camera, film, movie |
| 🔅 | `\u{1F505}` | dim button | brightness, button, dim, low |
| 🔆 | `\u{1F506}` | bright button | bright, brightness, button, light |
| 📶 | `\u{1F4F6}` | antenna bars | antenna, bar, bars, cell, communication, mobile, phone, signal, telephone |
| 🛜 | `\u{1F6DC}` | wireless | broadband, computer, connectivity, hotspot, internet, network, router, smartphone, wi-fi, wifi, wlan |
| 📳 | `\u{1F4F3}` | vibration mode | cell, communication, mobile, mode, phone, telephone, vibration |
| 📴 | `\u{1F4F4}` | mobile phone off | cell, mobile, off, phone, telephone |
| ♀ | `\u2640` | female sign | female, sign, woman |
| ♂ | `\u2642` | male sign | male, man, sign |
| ⚧ | `\u26A7` | transgender symbol | symbol, transgender |
| ⚕ | `\u2695` | medical symbol | aesculapius, medical, medicine, staff, symbol |
| ♻ | `\u267B` | recycling symbol | recycle, recycling, symbol |
| ⚜ | `\u269C` | fleur-de-lis | knights |
| 🔱 | `\u{1F531}` | trident emblem | anchor, emblem, poseidon, ship, tool, trident |
| 📛 | `\u{1F4DB}` | name badge | badge, name |
| 🔰 | `\u{1F530}` | Japanese symbol for beginner | beginner, chevron, green, Japanese, leaf, symbol, tool, yellow |
| ⭕ | `\u2B55` | hollow red circle | circle, heavy, hollow, large, o, red |
| ➰ | `\u27B0` | curly loop | curl, curly, loop |
| ➿ | `\u27BF` | double curly loop | curl, curly, double, loop |
| 〽 | `\u303D` | part alternation mark | alternation, mark, part |
| ✳ | `\u2733` | eight-spoked asterisk | *, asterisk, eight-spoked |
| ✴ | `\u2734` | eight-pointed star | *, eight-pointed, star |
| ❇ | `\u2747` | sparkle | * |
| © | `\u00A9` | copyright | C |
| ® | `\u00AE` | registered | R |
| ™ | `\u2122` | trade mark | mark, TM, trade, trademark |
| 🔟 | `\u{1F51F}` | keycap ten |  |
| 🔠 | `\u{1F520}` | input latin uppercase | ABCD, input, latin, letters, uppercase |
| 🔡 | `\u{1F521}` | input latin lowercase | abcd, input, latin, letters, lowercase |
| 🔢 | `\u{1F522}` | input numbers | 1234, input, numbers |
| 🔣 | `\u{1F523}` | input symbols | &, %, ♪, 〒, input, symbols |
| 🔤 | `\u{1F524}` | input latin letters | abc, alphabet, input, latin, letters |
| 🅰 | `\u{1F170}` | A button (blood type) | blood, button, type |
| 🆎 | `\u{1F18E}` | AB button (blood type) | AB, blood, button, type |
| 🅱 | `\u{1F171}` | B button (blood type) | B, blood, button, type |
| 🆑 | `\u{1F191}` | CL button | button, CL |
| 🆒 | `\u{1F192}` | COOL button | button, COOL |
| 🆓 | `\u{1F193}` | FREE button | button, FREE |
| ℹ | `\u2139` | information | I |
| 🆔 | `\u{1F194}` | ID button | button, ID, identity |
| Ⓜ | `\u24C2` | circled M | circle, circled, M |
| 🆕 | `\u{1F195}` | NEW button | button, NEW |
| 🆖 | `\u{1F196}` | NG button | button, NG |
| 🅾 | `\u{1F17E}` | O button (blood type) | blood, button, O, type |
| 🆗 | `\u{1F197}` | OK button | button, OK, okay |
| 🅿 | `\u{1F17F}` | P button | button, P, parking |
| 🆘 | `\u{1F198}` | SOS button | button, help, SOS |
| 🆙 | `\u{1F199}` | UP! button | button, mark, UP, UP! |
| 🆚 | `\u{1F19A}` | VS button | button, versus, VS |
| 🈁 | `\u{1F201}` | Japanese “here” button | button, here, Japanese, katakana |
| 🈂 | `\u{1F202}` | Japanese “service charge” button | button, charge, Japanese, katakana, service |
| 🈷 | `\u{1F237}` | Japanese “monthly amount” button | amount, button, ideograph, Japanese, monthly |
| 🈶 | `\u{1F236}` | Japanese “not free of charge” button | button, charge, free, ideograph, Japanese, not |
| 🈯 | `\u{1F22F}` | Japanese “reserved” button | button, ideograph, Japanese, reserved |
| 🉐 | `\u{1F250}` | Japanese “bargain” button | bargain, button, ideograph, Japanese |
| 🈹 | `\u{1F239}` | Japanese “discount” button | button, discount, ideograph, Japanese |
| 🈚 | `\u{1F21A}` | Japanese “free of charge” button | button, charge, free, ideograph, Japanese |
| 🈲 | `\u{1F232}` | Japanese “prohibited” button | button, ideograph, Japanese, prohibited |
| 🉑 | `\u{1F251}` | Japanese “acceptable” button | acceptable, button, ideograph, Japanese |
| 🈸 | `\u{1F238}` | Japanese “application” button | application, button, ideograph, Japanese |
| 🈴 | `\u{1F234}` | Japanese “passing grade” button | button, grade, ideograph, Japanese, passing |
| 🈳 | `\u{1F233}` | Japanese “vacancy” button | button, ideograph, Japanese, vacancy |
| ㊗ | `\u3297` | Japanese “congratulations” button | button, congratulations, ideograph, Japanese |
| ㊙ | `\u3299` | Japanese “secret” button | button, ideograph, Japanese, secret |
| 🈺 | `\u{1F23A}` | Japanese “open for business” button | business, button, ideograph, Japanese, open |
| 🈵 | `\u{1F235}` | Japanese “no vacancy” button | button, ideograph, Japanese, no, vacancy |
| 🏁 | `\u{1F3C1}` | chequered flag | checkered, chequered, finish, flag, flags, game, race, racing, sport, win |
| 🚩 | `\u{1F6A9}` | triangular flag | construction, flag, golf, post, triangular |
| 🎌 | `\u{1F38C}` | crossed flags | celebration, cross, crossed, flags, Japanese |
| 🏴 | `\u{1F3F4}` | black flag | black, flag, waving |
| 🏳 | `\u{1F3F3}` | white flag | flag, waving, white |

</details>

## Objects

![Objects](symbols/objects.png)

```text
👓 🕶 🥽 🥼 🦺 👔 👕 👖 🧣 🧤 🧥 🧦 👗 👘 🥻 🩱
🩲 🩳 👙 👚 🪭 👛 👜 👝 🛍 🎒 🩴 👞 👟 🥾 🥿 👠
👡 🩰 👢 🪮 👑 👒 🎩 🎓 🧢 🪖 ⛑ 📿 💄 💍 💎 🔇
🔈 🔉 🔊 📢 📣 📯 🔔 🔕 🎼 🎵 🎶 🎙 🎚 🎛 🎤 🎧
📻 🎷 🎺 🪗 🎸 🎹 🎻 🪕 🥁 🪘 🪇 🪈 📱 📲 ☎ 📞
📟 📠 🔋 🪫 🔌 💻 🖥 🖨 ⌨ 🖱 🖲 💽 💾 💿 📀 🧮
🎥 🎞 📽 🎬 📺 📷 📸 📹 📼 🔍 🔎 🕯 💡 🔦 🏮 🪔
📔 📕 📖 📗 📘 📙 📚 📓 📒 📃 📜 📄 📰 🗞 📑 🔖
🏷 🪙 💰 💴 💵 💶 💷 💸 💳 🧾 💹 ✉ 📧 📨 📩 📤
📥 📦 📫 📪 📬 📭 📮 🗳 ✏ ✒ 🖋 🖊 🖌 🖍 📝 💼
📁 📂 🗂 📅 📆 🗒 🗓 📇 📈 📉 📊 📋 📌 📍 📎 🖇
📏 📐 ✂ 🗃 🗄 🗑 🔒 🔓 🔏 🔐 🔑 🗝 🔨 🪓 ⛏ ⚒
🛠 🗡 ⚔ 💣 🪃 🏹 🛡 🪚 🔧 🪛 🔩 ⚙ 🗜 ⚖ 🦯 🔗
⛓ 🪝 🧰 🧲 🪜 ⚗ 🧪 🧫 🧬 🔬 🔭 📡 💉 🩸 💊 🩹
🩼 🩺 🩻 🚪 🛗 🪞 🪟 🛏 🛋 🪑 🚽 🪠 🚿 🛁 🪤 🪒
🧴 🧷 🧹 🧺 🧻 🪣 🧼 🫧 🪥 🧽 🧯 🛒 🚬 ⚰ 🪦 ⚱
🧿 🪬 🗿 🪧 🪪
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| 👓 | `\u{1F453}` | glasses | clothing, eye, eyeglasses, eyewear |
| 🕶 | `\u{1F576}` | sunglasses | dark, eye, eyewear, glasses |
| 🥽 | `\u{1F97D}` | goggles | dive, eye, protection, scuba, swimming, welding |
| 🥼 | `\u{1F97C}` | lab coat | clothes, coat, doctor, dr, experiment, jacket, lab, scientist, white |
| 🦺 | `\u{1F9BA}` | safety vest | emergency, safety, vest |
| 👔 | `\u{1F454}` | necktie | clothing, employed, serious, shirt, tie |
| 👕 | `\u{1F455}` | t-shirt | blue, casual, clothes, clothing, collar, dressed, shirt, shopping, tshirt, weekend |
| 👖 | `\u{1F456}` | jeans | blue, casual, clothes, clothing, denim, dressed, pants, shopping, trousers, weekend |
| 🧣 | `\u{1F9E3}` | scarf | bundle, cold, neck, up |
| 🧤 | `\u{1F9E4}` | gloves | hand |
| 🧥 | `\u{1F9E5}` | coat | brr, bundle, cold, jacket, up |
| 🧦 | `\u{1F9E6}` | socks | stocking |
| 👗 | `\u{1F457}` | dress | clothes, clothing, dressed, fancy, shopping |
| 👘 | `\u{1F458}` | kimono | clothing, comfortable |
| 🥻 | `\u{1F97B}` | sari | clothing, dress |
| 🩱 | `\u{1FA71}` | one-piece swimsuit | bathing, one-piece, suit, swimsuit |
| 🩲 | `\u{1FA72}` | briefs | bathing, one-piece, suit, swimsuit, underwear |
| 🩳 | `\u{1FA73}` | shorts | bathing, pants, suit, swimsuit, underwear |
| 👙 | `\u{1F459}` | bikini | bathing, beach, clothing, pool, suit, swim |
| 👚 | `\u{1F45A}` | woman’s clothes | blouse, clothes, clothing, collar, dress, dressed, lady, shirt, shopping, woman, woman’s |
| 🪭 | `\u{1FAAD}` | folding hand fan | clack, clap, cool, cooling, dance, fan, flirt, flutter, folding, hand, hot, shy |
| 👛 | `\u{1F45B}` | purse | clothes, clothing, coin, dress, fancy, handbag, shopping |
| 👜 | `\u{1F45C}` | handbag | bag, clothes, clothing, dress, lady, purse, shopping |
| 👝 | `\u{1F45D}` | clutch bag | bag, clothes, clothing, clutch, dress, handbag, pouch, purse |
| 🛍 | `\u{1F6CD}` | shopping bags | bag, bags, hotel, shopping |
| 🎒 | `\u{1F392}` | backpack | backpacking, bag, bookbag, education, rucksack, satchel, school |
| 🩴 | `\u{1FA74}` | thong sandal | beach, flip, flop, sandal, sandals, shoe, thong, thongs, zōri |
| 👞 | `\u{1F45E}` | man’s shoe | brown, clothes, clothing, feet, foot, kick, man, man’s, shoe, shoes, shopping |
| 👟 | `\u{1F45F}` | running shoe | athletic, clothes, clothing, fast, kick, running, shoe, shoes, shopping, sneaker, tennis |
| 🥾 | `\u{1F97E}` | hiking boot | backpacking, boot, brown, camping, hiking, outdoors, shoe |
| 🥿 | `\u{1F97F}` | flat shoe | ballet, comfy, flat, flats, shoe, slip-on, slipper |
| 👠 | `\u{1F460}` | high-heeled shoe | clothes, clothing, dress, fashion, heel, heels, high-heeled, shoe, shoes, shopping, stiletto, woman |
| 👡 | `\u{1F461}` | woman’s sandal | clothing, sandal, shoe, woman, woman’s |
| 🩰 | `\u{1FA70}` | ballet shoes | ballet, dance, shoes |
| 👢 | `\u{1F462}` | woman’s boot | boot, clothes, clothing, dress, shoe, shoes, shopping, woman, woman’s |
| 🪮 | `\u{1FAAE}` | hair pick | Afro, comb, groom, hair, pick |
| 👑 | `\u{1F451}` | crown | clothing, family, king, medieval, queen, royal, royalty, win |
| 👒 | `\u{1F452}` | woman’s hat | clothes, clothing, garden, hat, hats, party, woman, woman’s |
| 🎩 | `\u{1F3A9}` | top hat | clothes, clothing, fancy, formal, hat, magic, top, tophat |
| 🎓 | `\u{1F393}` | graduation cap | cap, celebration, clothing, education, graduation, hat, scholar |
| 🧢 | `\u{1F9E2}` | billed cap | baseball, bent, billed, cap, dad, hat |
| 🪖 | `\u{1FA96}` | military helmet | army, helmet, military, soldier, war, warrior |
| ⛑ | `\u26D1` | rescue worker’s helmet | aid, cross, face, hat, helmet, rescue, worker’s |
| 📿 | `\u{1F4FF}` | prayer beads | beads, clothing, necklace, prayer, religion |
| 💄 | `\u{1F484}` | lipstick | cosmetics, date, makeup |
| 💍 | `\u{1F48D}` | ring | diamond, engaged, engagement, married, romance, shiny, sparkling, wedding |
| 💎 | `\u{1F48E}` | gem stone | diamond, engagement, gem, jewel, money, romance, stone, wedding |
| 🔇 | `\u{1F507}` | muted speaker | mute, muted, quiet, silent, sound, speaker |
| 🔈 | `\u{1F508}` | speaker low volume | low, soft, sound, speaker, volume |
| 🔉 | `\u{1F509}` | speaker medium volume | medium, sound, speaker, volume |
| 🔊 | `\u{1F50A}` | speaker high volume | high, loud, music, sound, speaker, volume |
| 📢 | `\u{1F4E2}` | loudspeaker | address, communication, loud, public, sound |
| 📣 | `\u{1F4E3}` | megaphone | cheering, sound |
| 📯 | `\u{1F4EF}` | postal horn | horn, post, postal |
| 🔔 | `\u{1F514}` | bell | break, church, sound |
| 🔕 | `\u{1F515}` | bell with slash | bell, forbidden, mute, no, not, prohibited, quiet, silent, slash, sound |
| 🎼 | `\u{1F3BC}` | musical score | music, musical, note, score |
| 🎵 | `\u{1F3B5}` | musical note | music, musical, note, sound |
| 🎶 | `\u{1F3B6}` | musical notes | music, musical, note, notes, sound |
| 🎙 | `\u{1F399}` | studio microphone | mic, microphone, music, studio |
| 🎚 | `\u{1F39A}` | level slider | level, music, slider |
| 🎛 | `\u{1F39B}` | control knobs | control, knobs, music |
| 🎤 | `\u{1F3A4}` | microphone | karaoke, mic, music, sing, sound |
| 🎧 | `\u{1F3A7}` | headphone | earbud, sound |
| 📻 | `\u{1F4FB}` | radio | entertainment, tbt, video |
| 🎷 | `\u{1F3B7}` | saxophone | instrument, music, sax |
| 🎺 | `\u{1F3BA}` | trumpet | instrument, music |
| 🪗 | `\u{1FA97}` | accordion | box, concertina, instrument, music, squeeze, squeezebox |
| 🎸 | `\u{1F3B8}` | guitar | instrument, music, strat |
| 🎹 | `\u{1F3B9}` | musical keyboard | instrument, keyboard, music, musical, piano |
| 🎻 | `\u{1F3BB}` | violin | instrument, music |
| 🪕 | `\u{1FA95}` | banjo | music, stringed |
| 🥁 | `\u{1F941}` | drum | drumsticks, music |
| 🪘 | `\u{1FA98}` | long drum | beat, conga, drum, instrument, long, rhythm |
| 🪇 | `\u{1FA87}` | maracas | cha, dance, instrument, music, party, percussion, rattle, shake, shaker |
| 🪈 | `\u{1FA88}` | flute | band, fife, flautist, instrument, marching, music, orchestra, piccolo, pipe, recorder, woodwind |
| 📱 | `\u{1F4F1}` | mobile phone | cell, communication, mobile, phone, telephone |
| 📲 | `\u{1F4F2}` | mobile phone with arrow | arrow, build, call, cell, communication, mobile, phone, receive, telephone |
| ☎ | `\u260E` | telephone | phone |
| 📞 | `\u{1F4DE}` | telephone receiver | communication, phone, receiver, telephone, voip |
| 📟 | `\u{1F4DF}` | pager | communication |
| 📠 | `\u{1F4E0}` | fax machine | communication, fax, machine |
| 🔋 | `\u{1F50B}` | battery |  |
| 🪫 | `\u{1FAAB}` | low battery | battery, drained, electronic, energy, low, power |
| 🔌 | `\u{1F50C}` | electric plug | electric, electricity, plug |
| 💻 | `\u{1F4BB}` | laptop | computer, office, pc, personal |
| 🖥 | `\u{1F5A5}` | desktop computer | computer, desktop, monitor |
| 🖨 | `\u{1F5A8}` | printer | computer |
| ⌨ | `\u2328` | keyboard | computer |
| 🖱 | `\u{1F5B1}` | computer mouse | computer, mouse |
| 🖲 | `\u{1F5B2}` | trackball | computer |
| 💽 | `\u{1F4BD}` | computer disk | computer, disk, minidisk, optical |
| 💾 | `\u{1F4BE}` | floppy disk | computer, disk, floppy |
| 💿 | `\u{1F4BF}` | optical disk | blu-ray, CD, computer, disk, dvd, optical |
| 📀 | `\u{1F4C0}` | dvd | Blu-ray, cd, computer, disk, optical |
| 🧮 | `\u{1F9EE}` | abacus | calculation, calculator |
| 🎥 | `\u{1F3A5}` | movie camera | bollywood, camera, cinema, film, hollywood, movie, record |
| 🎞 | `\u{1F39E}` | film frames | cinema, film, frames, movie |
| 📽 | `\u{1F4FD}` | film projector | cinema, film, movie, projector, video |
| 🎬 | `\u{1F3AC}` | clapper board | action, board, clapper, movie |
| 📺 | `\u{1F4FA}` | television | tv, video |
| 📷 | `\u{1F4F7}` | camera | photo, selfie, snap, tbt, trip, video |
| 📸 | `\u{1F4F8}` | camera with flash | camera, flash, video |
| 📹 | `\u{1F4F9}` | video camera | camcorder, camera, tbt, video |
| 📼 | `\u{1F4FC}` | videocassette | old, school, tape, vcr, vhs, video |
| 🔍 | `\u{1F50D}` | magnifying glass tilted left | glass, lab, left, left-pointing, magnifying, science, search, tilted, tool |
| 🔎 | `\u{1F50E}` | magnifying glass tilted right | contact, glass, lab, magnifying, right, right-pointing, science, search, tilted, tool |
| 🕯 | `\u{1F56F}` | candle | light |
| 💡 | `\u{1F4A1}` | light bulb | bulb, comic, electric, idea, light |
| 🔦 | `\u{1F526}` | flashlight | electric, light, tool, torch |
| 🏮 | `\u{1F3EE}` | red paper lantern | bar, lantern, light, paper, red, restaurant |
| 🪔 | `\u{1FA94}` | diya lamp | diya, lamp, light, oil |
| 📔 | `\u{1F4D4}` | notebook with decorative cover | book, cover, decorated, decorative, education, notebook, school, writing |
| 📕 | `\u{1F4D5}` | closed book | book, closed, education |
| 📖 | `\u{1F4D6}` | open book | book, education, fantasy, knowledge, library, novels, open, reading |
| 📗 | `\u{1F4D7}` | green book | book, education, fantasy, green, library, reading |
| 📘 | `\u{1F4D8}` | blue book | blue, book, education, fantasy, library, reading |
| 📙 | `\u{1F4D9}` | orange book | book, education, fantasy, library, orange, reading |
| 📚 | `\u{1F4DA}` | books | book, education, fantasy, knowledge, library, novels, reading, school, study |
| 📓 | `\u{1F4D3}` | notebook |  |
| 📒 | `\u{1F4D2}` | ledger | notebook |
| 📃 | `\u{1F4C3}` | page with curl | curl, document, page, paper |
| 📜 | `\u{1F4DC}` | scroll | paper |
| 📄 | `\u{1F4C4}` | page facing up | document, facing, page, paper, up |
| 📰 | `\u{1F4F0}` | newspaper | communication, news, paper |
| 🗞 | `\u{1F5DE}` | rolled-up newspaper | news, newspaper, paper, rolled, rolled-up |
| 📑 | `\u{1F4D1}` | bookmark tabs | bookmark, mark, marker, tabs |
| 🔖 | `\u{1F516}` | bookmark | mark |
| 🏷 | `\u{1F3F7}` | label | tag |
| 🪙 | `\u{1FA99}` | coin | dollar, euro, gold, metal, money, rich, silver, treasure |
| 💰 | `\u{1F4B0}` | money bag | bag, bank, bet, billion, cash, cost, dollar, gold, million, money, moneybag, paid, paying, pot, rich, win |
| 💴 | `\u{1F4B4}` | yen banknote | bank, banknote, bill, currency, money, note, yen |
| 💵 | `\u{1F4B5}` | dollar banknote | bank, banknote, bill, currency, dollar, money, note |
| 💶 | `\u{1F4B6}` | euro banknote | 100, bank, banknote, bill, currency, euro, money, note, rich |
| 💷 | `\u{1F4B7}` | pound banknote | bank, banknote, bill, billion, cash, currency, money, note, pound, pounds |
| 💸 | `\u{1F4B8}` | money with wings | bank, banknote, bill, billion, cash, dollar, fly, million, money, note, pay, wings |
| 💳 | `\u{1F4B3}` | credit card | bank, card, cash, charge, credit, money, pay |
| 🧾 | `\u{1F9FE}` | receipt | accounting, bookkeeping, evidence, invoice, proof |
| 💹 | `\u{1F4B9}` | chart increasing with yen | bank, chart, currency, graph, growth, increasing, market, money, rise, trend, upward, yen |
| ✉ | `\u2709` | envelope | e-mail, email, letter |
| 📧 | `\u{1F4E7}` | e-mail | email, letter, mail |
| 📨 | `\u{1F4E8}` | incoming envelope | delivering, e-mail, email, envelope, incoming, letter, mail, receive, sent |
| 📩 | `\u{1F4E9}` | envelope with arrow | arrow, communication, down, e-mail, email, envelope, letter, mail, outgoing, send, sent |
| 📤 | `\u{1F4E4}` | outbox tray | box, email, letter, mail, outbox, sent, tray |
| 📥 | `\u{1F4E5}` | inbox tray | box, email, inbox, letter, mail, receive, tray, zero |
| 📦 | `\u{1F4E6}` | package | box, communication, delivery, parcel, shipping |
| 📫 | `\u{1F4EB}` | closed mailbox with raised flag | closed, communication, flag, mail, mailbox, postbox, raised |
| 📪 | `\u{1F4EA}` | closed mailbox with lowered flag | closed, flag, lowered, mail, mailbox, postbox |
| 📬 | `\u{1F4EC}` | open mailbox with raised flag | flag, mail, mailbox, open, postbox, raised |
| 📭 | `\u{1F4ED}` | open mailbox with lowered flag | flag, lowered, mail, mailbox, open, postbox |
| 📮 | `\u{1F4EE}` | postbox | mail, mailbox |
| 🗳 | `\u{1F5F3}` | ballot box with ballot | ballot, box |
| ✏ | `\u270F` | pencil |  |
| ✒ | `\u2712` | black nib | black, nib, pen |
| 🖋 | `\u{1F58B}` | fountain pen | fountain, pen |
| 🖊 | `\u{1F58A}` | pen | ballpoint |
| 🖌 | `\u{1F58C}` | paintbrush | painting |
| 🖍 | `\u{1F58D}` | crayon |  |
| 📝 | `\u{1F4DD}` | memo | communication, media, notes, pencil |
| 💼 | `\u{1F4BC}` | briefcase | office |
| 📁 | `\u{1F4C1}` | file folder | file, folder |
| 📂 | `\u{1F4C2}` | open file folder | file, folder, open |
| 🗂 | `\u{1F5C2}` | card index dividers | card, dividers, index |
| 📅 | `\u{1F4C5}` | calendar | date |
| 📆 | `\u{1F4C6}` | tear-off calendar | calendar, tear-off |
| 🗒 | `\u{1F5D2}` | spiral notepad | note, notepad, pad, spiral |
| 🗓 | `\u{1F5D3}` | spiral calendar | calendar, pad, spiral |
| 📇 | `\u{1F4C7}` | card index | card, index, old, rolodex, school |
| 📈 | `\u{1F4C8}` | chart increasing | chart, data, graph, growth, increasing, right, trend, up, upward |
| 📉 | `\u{1F4C9}` | chart decreasing | chart, data, decreasing, down, downward, graph, negative, trend |
| 📊 | `\u{1F4CA}` | bar chart | bar, chart, data, graph |
| 📋 | `\u{1F4CB}` | clipboard | do, list, notes |
| 📌 | `\u{1F4CC}` | pushpin | collage, pin |
| 📍 | `\u{1F4CD}` | round pushpin | location, map, pin, pushpin, round |
| 📎 | `\u{1F4CE}` | paperclip |  |
| 🖇 | `\u{1F587}` | linked paperclips | link, linked, paperclip, paperclips |
| 📏 | `\u{1F4CF}` | straight ruler | angle, edge, math, ruler, straight, straightedge |
| 📐 | `\u{1F4D0}` | triangular ruler | angle, math, rule, ruler, set, slide, triangle, triangular |
| ✂ | `\u2702` | scissors | cut, cutting, paper, tool |
| 🗃 | `\u{1F5C3}` | card file box | box, card, file |
| 🗄 | `\u{1F5C4}` | file cabinet | cabinet, file, filing, paper |
| 🗑 | `\u{1F5D1}` | wastebasket | can, garbage, trash, waste |
| 🔒 | `\u{1F512}` | locked | closed, lock, private |
| 🔓 | `\u{1F513}` | unlocked | cracked, lock, open, unlock |
| 🔏 | `\u{1F50F}` | locked with pen | ink, lock, locked, nib, pen, privacy |
| 🔐 | `\u{1F510}` | locked with key | bike, closed, key, lock, locked, secure |
| 🔑 | `\u{1F511}` | key | keys, lock, major, password, unlock |
| 🗝 | `\u{1F5DD}` | old key | clue, key, lock, old |
| 🔨 | `\u{1F528}` | hammer | home, improvement, repairs, tool |
| 🪓 | `\u{1FA93}` | axe | ax, chop, hatchet, split, wood |
| ⛏ | `\u26CF` | pick | hammer, mining, tool |
| ⚒ | `\u2692` | hammer and pick | hammer, pick, tool |
| 🛠 | `\u{1F6E0}` | hammer and wrench | hammer, spanner, tool, wrench |
| 🗡 | `\u{1F5E1}` | dagger | knife, weapon |
| ⚔ | `\u2694` | crossed swords | crossed, swords, weapon |
| 💣 | `\u{1F4A3}` | bomb | boom, comic, dangerous, explosion, hot |
| 🪃 | `\u{1FA83}` | boomerang | rebound, repercussion, weapon |
| 🏹 | `\u{1F3F9}` | bow and arrow | archer, archery, arrow, bow, Sagittarius, tool, weapon, zodiac |
| 🛡 | `\u{1F6E1}` | shield | weapon |
| 🪚 | `\u{1FA9A}` | carpentry saw | carpenter, carpentry, cut, lumber, saw, tool, trim |
| 🔧 | `\u{1F527}` | wrench | home, improvement, spanner, tool |
| 🪛 | `\u{1FA9B}` | screwdriver | flathead, handy, screw, tool |
| 🔩 | `\u{1F529}` | nut and bolt | bolt, home, improvement, nut, tool |
| ⚙ | `\u2699` | gear | cog, cogwheel, tool |
| 🗜 | `\u{1F5DC}` | clamp | compress, tool, vice |
| ⚖ | `\u2696` | balance scale | balance, justice, Libra, scale, scales, tool, weight, zodiac |
| 🦯 | `\u{1F9AF}` | white cane | accessibility, blind, cane, probing, white |
| 🔗 | `\u{1F517}` | link | links |
| ⛓ | `\u26D3` | chains | chain |
| 🪝 | `\u{1FA9D}` | hook | catch, crook, curve, ensnare, point, selling |
| 🧰 | `\u{1F9F0}` | toolbox | box, chest, mechanic, red, tool |
| 🧲 | `\u{1F9F2}` | magnet | attraction, horseshoe, magnetic, negative, positive, shape, u |
| 🪜 | `\u{1FA9C}` | ladder | climb, rung, step |
| ⚗ | `\u2697` | alembic | chemistry, tool |
| 🧪 | `\u{1F9EA}` | test tube | chemist, chemistry, experiment, lab, science, test, tube |
| 🧫 | `\u{1F9EB}` | petri dish | bacteria, biologist, biology, culture, dish, lab, petri |
| 🧬 | `\u{1F9EC}` | dna | biologist, evolution, gene, genetics, life |
| 🔬 | `\u{1F52C}` | microscope | experiment, lab, science, tool |
| 🔭 | `\u{1F52D}` | telescope | contact, extraterrestrial, science, tool |
| 📡 | `\u{1F4E1}` | satellite antenna | aliens, antenna, contact, dish, satellite, science |
| 💉 | `\u{1F489}` | syringe | doctor, flu, medicine, needle, shot, sick, tool, vaccination |
| 🩸 | `\u{1FA78}` | drop of blood | bleed, blood, donation, drop, injury, medicine, menstruation |
| 💊 | `\u{1F48A}` | pill | doctor, drugs, medicated, medicine, pills, sick, vitamin |
| 🩹 | `\u{1FA79}` | adhesive bandage | adhesive, bandage |
| 🩼 | `\u{1FA7C}` | crutch | aid, cane, disability, help, hurt, injured, mobility, stick |
| 🩺 | `\u{1FA7A}` | stethoscope | doctor, heart, medicine |
| 🩻 | `\u{1FA7B}` | x-ray | bones, doctor, medical, skeleton, skull, xray |
| 🚪 | `\u{1F6AA}` | door | back, closet, front |
| 🛗 | `\u{1F6D7}` | elevator | accessibility, hoist, lift |
| 🪞 | `\u{1FA9E}` | mirror | makeup, reflection, reflector, speculum |
| 🪟 | `\u{1FA9F}` | window | air, frame, fresh, opening, transparent, view |
| 🛏 | `\u{1F6CF}` | bed | hotel, sleep |
| 🛋 | `\u{1F6CB}` | couch and lamp | couch, hotel, lamp |
| 🪑 | `\u{1FA91}` | chair | seat, sit |
| 🚽 | `\u{1F6BD}` | toilet | bathroom |
| 🪠 | `\u{1FAA0}` | plunger | cup, force, plumber, poop, suction, toilet |
| 🚿 | `\u{1F6BF}` | shower | water |
| 🛁 | `\u{1F6C1}` | bathtub | bath |
| 🪤 | `\u{1FAA4}` | mouse trap | bait, cheese, lure, mouse, mousetrap, snare, trap |
| 🪒 | `\u{1FA92}` | razor | sharp, shave |
| 🧴 | `\u{1F9F4}` | lotion bottle | bottle, lotion, moisturizer, shampoo, sunscreen |
| 🧷 | `\u{1F9F7}` | safety pin | diaper, pin, punk, rock, safety |
| 🧹 | `\u{1F9F9}` | broom | cleaning, sweeping, witch |
| 🧺 | `\u{1F9FA}` | basket | farming, laundry, picnic |
| 🧻 | `\u{1F9FB}` | roll of paper | paper, roll, toilet, towels |
| 🪣 | `\u{1FAA3}` | bucket | cask, pail, vat |
| 🧼 | `\u{1F9FC}` | soap | bar, bathing, clean, cleaning, lather, soapdish |
| 🫧 | `\u{1FAE7}` | bubbles | bubble, burp, clean, floating, pearl, soap, underwater |
| 🪥 | `\u{1FAA5}` | toothbrush | bathroom, brush, clean, dental, hygiene, teeth, toiletry |
| 🧽 | `\u{1F9FD}` | sponge | absorbing, cleaning, porous, soak |
| 🧯 | `\u{1F9EF}` | fire extinguisher | extinguish, extinguisher, fire, quench |
| 🛒 | `\u{1F6D2}` | shopping cart | cart, shopping, trolley |
| 🚬 | `\u{1F6AC}` | cigarette | smoking |
| ⚰ | `\u26B0` | coffin | dead, death, vampire |
| 🪦 | `\u{1FAA6}` | headstone | cemetery, dead, grave, graveyard, memorial, rip, tomb, tombstone |
| ⚱ | `\u26B1` | funeral urn | ashes, death, funeral, urn |
| 🧿 | `\u{1F9FF}` | nazar amulet | amulet, bead, blue, charm, evil-eye, nazar, talisman |
| 🪬 | `\u{1FAAC}` | hamsa | amulet, Fatima, fortune, guide, hand, Mary, Miriam, palm, protect, protection |
| 🗿 | `\u{1F5FF}` | moai | face, moyai, statue, stoneface, travel |
| 🪧 | `\u{1FAA7}` | placard | card, demonstration, notice, picket, plaque, protest, sign |
| 🪪 | `\u{1FAAA}` | identification card | card, credentials, document, ID, identification, license, security |

</details>

## Miscellaneous symbols

![Miscellaneous symbols](symbols/miscellaneous-symbols.png)

```text
★ ☆ ☇ ☈ ☉ ☊ ☋ ☌ ☍ ☏ ☓ ☖ ☗ ☙ ☚ ☛
☜ ☞ ☟ ☡ ☤ ☥ ☧ ☨ ☩ ☫ ☬ ☭ ☰ ☱ ☲ ☳
☴ ☵ ☶ ☷ ☻ ☼ ☽ ☾ ☿ ♁ ♃ ♄ ♅ ♆ ♇ ♔
♕ ♖ ♗ ♘ ♙ ♚ ♛ ♜ ♝ ♞ ♡ ♢ ♤ ♧ ♩ ♪
♫ ♬ ♭ ♮ ♯ ♰ ♱ ♲ ♳ ♴ ♵ ♶ ♷ ♸ ♹ ♺
♼ ♽ ⚀ ⚁ ⚂ ⚃ ⚄ ⚅ ⚆ ⚇ ⚈ ⚉ ⚊ ⚋ ⚌ ⚍
⚎ ⚏ ⚐ ⚑ ⚘ ⚚ ⚝ ⚞ ⚟ ⚢ ⚣ ⚤ ⚥ ⚦ ⚨ ⚩
⚬ ⚭ ⚮ ⚯ ⚲ ⚳ ⚴ ⚵ ⚶ ⚷ ⚸ ⚹ ⚺ ⚻ ⚼ ⚿
⛀ ⛁ ⛂ ⛃ ⛆ ⛇ ⛉ ⛊ ⛋ ⛌ ⛍ ⛐ ⛒ ⛕ ⛖ ⛗
⛘ ⛙ ⛚ ⛛ ⛜ ⛝ ⛞ ⛟ ⛠ ⛡ ⛢ ⛣ ⛤ ⛥ ⛦ ⛧
⛨ ⛫ ⛬ ⛭ ⛮ ⛯ ⛶ ⛻ ⛼ ⛾ ⛿
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| ★ | `\u2605` | black star |  |
| ☆ | `\u2606` | white star |  |
| ☇ | `\u2607` | lightning |  |
| ☈ | `\u2608` | thunderstorm |  |
| ☉ | `\u2609` | sun |  |
| ☊ | `\u260A` | ascending node |  |
| ☋ | `\u260B` | descending node |  |
| ☌ | `\u260C` | conjunction |  |
| ☍ | `\u260D` | opposition |  |
| ☏ | `\u260F` | white telephone |  |
| ☓ | `\u2613` | saltire |  |
| ☖ | `\u2616` | white shogi piece |  |
| ☗ | `\u2617` | black shogi piece |  |
| ☙ | `\u2619` | reversed rotated floral heart bullet |  |
| ☚ | `\u261A` | black left pointing index |  |
| ☛ | `\u261B` | black right pointing index |  |
| ☜ | `\u261C` | white left pointing index |  |
| ☞ | `\u261E` | white right pointing index |  |
| ☟ | `\u261F` | white down pointing index |  |
| ☡ | `\u2621` | caution sign |  |
| ☤ | `\u2624` | caduceus |  |
| ☥ | `\u2625` | ankh |  |
| ☧ | `\u2627` | chi rho |  |
| ☨ | `\u2628` | cross of lorraine |  |
| ☩ | `\u2629` | cross of jerusalem |  |
| ☫ | `\u262B` | farsi symbol |  |
| ☬ | `\u262C` | adi shakti |  |
| ☭ | `\u262D` | hammer and sickle |  |
| ☰ | `\u2630` | trigram for heaven |  |
| ☱ | `\u2631` | trigram for lake |  |
| ☲ | `\u2632` | trigram for fire |  |
| ☳ | `\u2633` | trigram for thunder |  |
| ☴ | `\u2634` | trigram for wind |  |
| ☵ | `\u2635` | trigram for water |  |
| ☶ | `\u2636` | trigram for mountain |  |
| ☷ | `\u2637` | trigram for earth |  |
| ☻ | `\u263B` | black smiling face |  |
| ☼ | `\u263C` | white sun with rays |  |
| ☽ | `\u263D` | first quarter moon |  |
| ☾ | `\u263E` | last quarter moon |  |
| ☿ | `\u263F` | mercury |  |
| ♁ | `\u2641` | earth |  |
| ♃ | `\u2643` | jupiter |  |
| ♄ | `\u2644` | saturn |  |
| ♅ | `\u2645` | uranus |  |
| ♆ | `\u2646` | neptune |  |
| ♇ | `\u2647` | pluto |  |
| ♔ | `\u2654` | white chess king |  |
| ♕ | `\u2655` | white chess queen |  |
| ♖ | `\u2656` | white chess rook |  |
| ♗ | `\u2657` | white chess bishop |  |
| ♘ | `\u2658` | white chess knight |  |
| ♙ | `\u2659` | white chess pawn |  |
| ♚ | `\u265A` | black chess king |  |
| ♛ | `\u265B` | black chess queen |  |
| ♜ | `\u265C` | black chess rook |  |
| ♝ | `\u265D` | black chess bishop |  |
| ♞ | `\u265E` | black chess knight |  |
| ♡ | `\u2661` | white heart suit |  |
| ♢ | `\u2662` | white diamond suit |  |
| ♤ | `\u2664` | white spade suit |  |
| ♧ | `\u2667` | white club suit |  |
| ♩ | `\u2669` | quarter note |  |
| ♪ | `\u266A` | eighth note | eighth, music, note |
| ♫ | `\u266B` | beamed eighth notes |  |
| ♬ | `\u266C` | beamed sixteenth notes |  |
| ♭ | `\u266D` | flat | bemolle, music, note |
| ♮ | `\u266E` | music natural sign |  |
| ♯ | `\u266F` | sharp | dièse, diesis, music, note |
| ♰ | `\u2670` | west syriac cross |  |
| ♱ | `\u2671` | east syriac cross |  |
| ♲ | `\u2672` | universal recycling symbol |  |
| ♳ | `\u2673` | recycling symbol for type-1 plastics |  |
| ♴ | `\u2674` | recycling symbol for type-2 plastics |  |
| ♵ | `\u2675` | recycling symbol for type-3 plastics |  |
| ♶ | `\u2676` | recycling symbol for type-4 plastics |  |
| ♷ | `\u2677` | recycling symbol for type-5 plastics |  |
| ♸ | `\u2678` | recycling symbol for type-6 plastics |  |
| ♹ | `\u2679` | recycling symbol for type-7 plastics |  |
| ♺ | `\u267A` | recycling symbol for generic materials |  |
| ♼ | `\u267C` | recycled paper symbol |  |
| ♽ | `\u267D` | partially-recycled paper symbol |  |
| ⚀ | `\u2680` | die face-1 |  |
| ⚁ | `\u2681` | die face-2 |  |
| ⚂ | `\u2682` | die face-3 |  |
| ⚃ | `\u2683` | die face-4 |  |
| ⚄ | `\u2684` | die face-5 |  |
| ⚅ | `\u2685` | die face-6 |  |
| ⚆ | `\u2686` | white circle with dot right |  |
| ⚇ | `\u2687` | white circle with two dots |  |
| ⚈ | `\u2688` | black circle with white dot right |  |
| ⚉ | `\u2689` | black circle with two white dots |  |
| ⚊ | `\u268A` | monogram for yang |  |
| ⚋ | `\u268B` | monogram for yin |  |
| ⚌ | `\u268C` | digram for greater yang |  |
| ⚍ | `\u268D` | digram for lesser yin |  |
| ⚎ | `\u268E` | digram for lesser yang |  |
| ⚏ | `\u268F` | digram for greater yin |  |
| ⚐ | `\u2690` | white flag |  |
| ⚑ | `\u2691` | black flag |  |
| ⚘ | `\u2698` | flower |  |
| ⚚ | `\u269A` | staff of hermes |  |
| ⚝ | `\u269D` | outlined white star |  |
| ⚞ | `\u269E` | three lines converging right |  |
| ⚟ | `\u269F` | three lines converging left |  |
| ⚢ | `\u26A2` | doubled female sign |  |
| ⚣ | `\u26A3` | doubled male sign |  |
| ⚤ | `\u26A4` | interlocked female and male sign |  |
| ⚥ | `\u26A5` | male and female sign |  |
| ⚦ | `\u26A6` | male with stroke sign |  |
| ⚨ | `\u26A8` | vertical male with stroke sign |  |
| ⚩ | `\u26A9` | horizontal male with stroke sign |  |
| ⚬ | `\u26AC` | medium small white circle |  |
| ⚭ | `\u26AD` | marriage symbol |  |
| ⚮ | `\u26AE` | divorce symbol |  |
| ⚯ | `\u26AF` | unmarried partnership symbol |  |
| ⚲ | `\u26B2` | neuter |  |
| ⚳ | `\u26B3` | ceres |  |
| ⚴ | `\u26B4` | pallas |  |
| ⚵ | `\u26B5` | juno |  |
| ⚶ | `\u26B6` | vesta |  |
| ⚷ | `\u26B7` | chiron |  |
| ⚸ | `\u26B8` | black moon lilith |  |
| ⚹ | `\u26B9` | sextile |  |
| ⚺ | `\u26BA` | semisextile |  |
| ⚻ | `\u26BB` | quincunx |  |
| ⚼ | `\u26BC` | sesquiquadrate |  |
| ⚿ | `\u26BF` | squared key |  |
| ⛀ | `\u26C0` | white draughts man |  |
| ⛁ | `\u26C1` | white draughts king |  |
| ⛂ | `\u26C2` | black draughts man |  |
| ⛃ | `\u26C3` | black draughts king |  |
| ⛆ | `\u26C6` | rain |  |
| ⛇ | `\u26C7` | black snowman |  |
| ⛉ | `\u26C9` | turned white shogi piece |  |
| ⛊ | `\u26CA` | turned black shogi piece |  |
| ⛋ | `\u26CB` | white diamond in square |  |
| ⛌ | `\u26CC` | crossing lanes |  |
| ⛍ | `\u26CD` | disabled car |  |
| ⛐ | `\u26D0` | car sliding |  |
| ⛒ | `\u26D2` | circled crossing lanes |  |
| ⛕ | `\u26D5` | alternate one-way left way traffic |  |
| ⛖ | `\u26D6` | black two-way left way traffic |  |
| ⛗ | `\u26D7` | white two-way left way traffic |  |
| ⛘ | `\u26D8` | black left lane merge |  |
| ⛙ | `\u26D9` | white left lane merge |  |
| ⛚ | `\u26DA` | drive slow sign |  |
| ⛛ | `\u26DB` | heavy white down-pointing triangle |  |
| ⛜ | `\u26DC` | left closed entry |  |
| ⛝ | `\u26DD` | squared saltire |  |
| ⛞ | `\u26DE` | falling diagonal in white circle in black square |  |
| ⛟ | `\u26DF` | black truck |  |
| ⛠ | `\u26E0` | restricted left entry-1 |  |
| ⛡ | `\u26E1` | restricted left entry-2 |  |
| ⛢ | `\u26E2` | astronomical symbol for uranus |  |
| ⛣ | `\u26E3` | heavy circle with stroke and two dots above |  |
| ⛤ | `\u26E4` | pentagram |  |
| ⛥ | `\u26E5` | right-handed interlaced pentagram |  |
| ⛦ | `\u26E6` | left-handed interlaced pentagram |  |
| ⛧ | `\u26E7` | inverted pentagram |  |
| ⛨ | `\u26E8` | black cross on shield |  |
| ⛫ | `\u26EB` | castle |  |
| ⛬ | `\u26EC` | historic site |  |
| ⛭ | `\u26ED` | gear without hub |  |
| ⛮ | `\u26EE` | gear with handles |  |
| ⛯ | `\u26EF` | map symbol for lighthouse |  |
| ⛶ | `\u26F6` | square four corners |  |
| ⛻ | `\u26FB` | japanese bank symbol |  |
| ⛼ | `\u26FC` | headstone graveyard symbol |  |
| ⛾ | `\u26FE` | cup on black square |  |
| ⛿ | `\u26FF` | white flag with horizontal middle black stripe |  |

</details>

## Dingbats

![Dingbats](symbols/dingbats.png)

```text
✀ ✁ ✃ ✄ ✆ ✇ ✎ ✐ ✑ ✙ ✚ ✛ ✜ ✞ ✟ ✠
✢ ✣ ✤ ✥ ✦ ✧ ✩ ✪ ✫ ✬ ✭ ✮ ✯ ✰ ✱ ✲
✵ ✶ ✷ ✸ ✹ ✺ ✻ ✼ ✽ ✾ ✿ ❀ ❁ ❂ ❃ ❅
❆ ❈ ❉ ❊ ❋ ❍ ❏ ❐ ❑ ❒ ❖ ❘ ❙ ❚ ❛ ❜
❝ ❞ ❟ ❠ ❡ ❢ ❥ ❦ ❧ ❨ ❩ ❪ ❫ ❬ ❭ ❮
❯ ❰ ❱ ❲ ❳ ❴ ❵ ❶ ❷ ❸ ❹ ❺ ❻ ❼ ❽ ❾
❿ ➀ ➁ ➂ ➃ ➄ ➅ ➆ ➇ ➈ ➉ ➊ ➋ ➌ ➍ ➎
➏ ➐ ➑ ➒ ➓
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| ✀ | `\u2700` | black safety scissors |  |
| ✁ | `\u2701` | upper blade scissors |  |
| ✃ | `\u2703` | lower blade scissors |  |
| ✄ | `\u2704` | white scissors |  |
| ✆ | `\u2706` | telephone location sign |  |
| ✇ | `\u2707` | tape drive |  |
| ✎ | `\u270E` | lower right pencil |  |
| ✐ | `\u2710` | upper right pencil |  |
| ✑ | `\u2711` | white nib |  |
| ✙ | `\u2719` | outlined greek cross |  |
| ✚ | `\u271A` | heavy greek cross |  |
| ✛ | `\u271B` | open centre cross |  |
| ✜ | `\u271C` | heavy open centre cross |  |
| ✞ | `\u271E` | shadowed white latin cross |  |
| ✟ | `\u271F` | outlined latin cross |  |
| ✠ | `\u2720` | maltese cross |  |
| ✢ | `\u2722` | four teardrop-spoked asterisk |  |
| ✣ | `\u2723` | four balloon-spoked asterisk |  |
| ✤ | `\u2724` | heavy four balloon-spoked asterisk |  |
| ✥ | `\u2725` | four club-spoked asterisk |  |
| ✦ | `\u2726` | black four pointed star |  |
| ✧ | `\u2727` | white four pointed star |  |
| ✩ | `\u2729` | stress outlined white star |  |
| ✪ | `\u272A` | circled white star |  |
| ✫ | `\u272B` | open centre black star |  |
| ✬ | `\u272C` | black centre white star |  |
| ✭ | `\u272D` | outlined black star |  |
| ✮ | `\u272E` | heavy outlined black star |  |
| ✯ | `\u272F` | pinwheel star |  |
| ✰ | `\u2730` | shadowed white star |  |
| ✱ | `\u2731` | heavy asterisk |  |
| ✲ | `\u2732` | open centre asterisk |  |
| ✵ | `\u2735` | eight pointed pinwheel star |  |
| ✶ | `\u2736` | six pointed black star |  |
| ✷ | `\u2737` | eight pointed rectilinear black star |  |
| ✸ | `\u2738` | heavy eight pointed rectilinear black star |  |
| ✹ | `\u2739` | twelve pointed black star |  |
| ✺ | `\u273A` | sixteen pointed asterisk |  |
| ✻ | `\u273B` | teardrop-spoked asterisk |  |
| ✼ | `\u273C` | open centre teardrop-spoked asterisk |  |
| ✽ | `\u273D` | heavy teardrop-spoked asterisk |  |
| ✾ | `\u273E` | six petalled black and white florette |  |
| ✿ | `\u273F` | black florette |  |
| ❀ | `\u2740` | white florette |  |
| ❁ | `\u2741` | eight petalled outlined black florette |  |
| ❂ | `\u2742` | circled open centre eight pointed star |  |
| ❃ | `\u2743` | heavy teardrop-spoked pinwheel asterisk |  |
| ❅ | `\u2745` | tight trifoliate snowflake |  |
| ❆ | `\u2746` | heavy chevron snowflake |  |
| ❈ | `\u2748` | heavy sparkle |  |
| ❉ | `\u2749` | balloon-spoked asterisk |  |
| ❊ | `\u274A` | eight teardrop-spoked propeller asterisk |  |
| ❋ | `\u274B` | heavy eight teardrop-spoked propeller asterisk |  |
| ❍ | `\u274D` | shadowed white circle |  |
| ❏ | `\u274F` | lower right drop-shadowed white square |  |
| ❐ | `\u2750` | upper right drop-shadowed white square |  |
| ❑ | `\u2751` | lower right shadowed white square |  |
| ❒ | `\u2752` | upper right shadowed white square |  |
| ❖ | `\u2756` | black diamond minus white x |  |
| ❘ | `\u2758` | light vertical bar |  |
| ❙ | `\u2759` | medium vertical bar |  |
| ❚ | `\u275A` | heavy vertical bar |  |
| ❛ | `\u275B` | heavy single turned comma quotation mark ornament |  |
| ❜ | `\u275C` | heavy single comma quotation mark ornament |  |
| ❝ | `\u275D` | heavy double turned comma quotation mark ornament |  |
| ❞ | `\u275E` | heavy double comma quotation mark ornament |  |
| ❟ | `\u275F` | heavy low single comma quotation mark ornament |  |
| ❠ | `\u2760` | heavy low double comma quotation mark ornament |  |
| ❡ | `\u2761` | curved stem paragraph sign ornament |  |
| ❢ | `\u2762` | heavy exclamation mark ornament |  |
| ❥ | `\u2765` | rotated heavy black heart bullet |  |
| ❦ | `\u2766` | floral heart |  |
| ❧ | `\u2767` | rotated floral heart bullet |  |
| ❨ | `\u2768` | medium left parenthesis ornament |  |
| ❩ | `\u2769` | medium right parenthesis ornament |  |
| ❪ | `\u276A` | medium flattened left parenthesis ornament |  |
| ❫ | `\u276B` | medium flattened right parenthesis ornament |  |
| ❬ | `\u276C` | medium left-pointing angle bracket ornament |  |
| ❭ | `\u276D` | medium right-pointing angle bracket ornament |  |
| ❮ | `\u276E` | heavy left-pointing angle quotation mark ornament |  |
| ❯ | `\u276F` | heavy right-pointing angle quotation mark ornament |  |
| ❰ | `\u2770` | heavy left-pointing angle bracket ornament |  |
| ❱ | `\u2771` | heavy right-pointing angle bracket ornament |  |
| ❲ | `\u2772` | light left tortoise shell bracket ornament |  |
| ❳ | `\u2773` | light right tortoise shell bracket ornament |  |
| ❴ | `\u2774` | medium left curly bracket ornament |  |
| ❵ | `\u2775` | medium right curly bracket ornament |  |
| ❶ | `\u2776` | dingbat negative circled digit one |  |
| ❷ | `\u2777` | dingbat negative circled digit two |  |
| ❸ | `\u2778` | dingbat negative circled digit three |  |
| ❹ | `\u2779` | dingbat negative circled digit four |  |
| ❺ | `\u277A` | dingbat negative circled digit five |  |
| ❻ | `\u277B` | dingbat negative circled digit six |  |
| ❼ | `\u277C` | dingbat negative circled digit seven |  |
| ❽ | `\u277D` | dingbat negative circled digit eight |  |
| ❾ | `\u277E` | dingbat negative circled digit nine |  |
| ❿ | `\u277F` | dingbat negative circled number ten |  |
| ➀ | `\u2780` | dingbat circled sans-serif digit one |  |
| ➁ | `\u2781` | dingbat circled sans-serif digit two |  |
| ➂ | `\u2782` | dingbat circled sans-serif digit three |  |
| ➃ | `\u2783` | dingbat circled sans-serif digit four |  |
| ➄ | `\u2784` | dingbat circled sans-serif digit five |  |
| ➅ | `\u2785` | dingbat circled sans-serif digit six |  |
| ➆ | `\u2786` | dingbat circled sans-serif digit seven |  |
| ➇ | `\u2787` | dingbat circled sans-serif digit eight |  |
| ➈ | `\u2788` | dingbat circled sans-serif digit nine |  |
| ➉ | `\u2789` | dingbat circled sans-serif number ten |  |
| ➊ | `\u278A` | dingbat negative circled sans-serif digit one |  |
| ➋ | `\u278B` | dingbat negative circled sans-serif digit two |  |
| ➌ | `\u278C` | dingbat negative circled sans-serif digit three |  |
| ➍ | `\u278D` | dingbat negative circled sans-serif digit four |  |
| ➎ | `\u278E` | dingbat negative circled sans-serif digit five |  |
| ➏ | `\u278F` | dingbat negative circled sans-serif digit six |  |
| ➐ | `\u2790` | dingbat negative circled sans-serif digit seven |  |
| ➑ | `\u2791` | dingbat negative circled sans-serif digit eight |  |
| ➒ | `\u2792` | dingbat negative circled sans-serif digit nine |  |
| ➓ | `\u2793` | dingbat negative circled sans-serif number ten |  |

</details>

## More pictographs

![More pictographs](symbols/more-pictographs.png)

```text
🌢 🌣 🎔 🎕 🎘 🎜 🎝 🏱 🏲 🏶 📾 🔾 🔿 🕀 🕁 🕂
🕃 🕄 🕅 🕆 🕇 🕈 🕏 🕨 🕩 🕪 🕫 🕬 🕭 🕮 🕱 🕲
🕻 🕼 🕽 🕾 🕿 🖀 🖁 🖂 🖃 🖄 🖅 🖆 🖈 🖉 🖎 🖏
🖑 🖒 🖓 🖔 🖗 🖘 🖙 🖚 🖛 🖜 🖝 🖞 🖟 🖠 🖡 🖢
🖣 🖦 🖧 🖩 🖪 🖫 🖬 🖭 🖮 🖯 🖰 🖳 🖴 🖵 🖶 🖷
🖸 🖹 🖺 🖻 🖽 🖾 🖿 🗀 🗁 🗅 🗆 🗇 🗈 🗉 🗊 🗋
🗌 🗍 🗎 🗏 🗐 🗔 🗕 🗖 🗗 🗘 🗙 🗚 🗛 🗟 🗠 🗢
🗤 🗥 🗦 🗧 🗩 🗪 🗫 🗬 🗭 🗮 🗰 🗱 🗲 🗴 🗵 🗶
🗷 🗸 🗹 🛆 🛇 🛈 🛉 🛊 🛓 🛔 🛦 🛧 🛨 🛪 🛱 🛲
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| 🌢 | `\u{1F322}` | black droplet |  |
| 🌣 | `\u{1F323}` | white sun |  |
| 🎔 | `\u{1F394}` | heart with tip on the left |  |
| 🎕 | `\u{1F395}` | bouquet of flowers |  |
| 🎘 | `\u{1F398}` | musical keyboard with jacks |  |
| 🎜 | `\u{1F39C}` | beamed ascending musical notes |  |
| 🎝 | `\u{1F39D}` | beamed descending musical notes |  |
| 🏱 | `\u{1F3F1}` | white pennant |  |
| 🏲 | `\u{1F3F2}` | black pennant |  |
| 🏶 | `\u{1F3F6}` | black rosette |  |
| 📾 | `\u{1F4FE}` | portable stereo |  |
| 🔾 | `\u{1F53E}` | lower right shadowed white circle |  |
| 🔿 | `\u{1F53F}` | upper right shadowed white circle |  |
| 🕀 | `\u{1F540}` | circled cross pommee |  |
| 🕁 | `\u{1F541}` | cross pommee with half-circle below |  |
| 🕂 | `\u{1F542}` | cross pommee |  |
| 🕃 | `\u{1F543}` | notched left semicircle with three dots |  |
| 🕄 | `\u{1F544}` | notched right semicircle with three dots |  |
| 🕅 | `\u{1F545}` | symbol for marks chapter |  |
| 🕆 | `\u{1F546}` | white latin cross |  |
| 🕇 | `\u{1F547}` | heavy latin cross |  |
| 🕈 | `\u{1F548}` | celtic cross |  |
| 🕏 | `\u{1F54F}` | bowl of hygieia |  |
| 🕨 | `\u{1F568}` | right speaker |  |
| 🕩 | `\u{1F569}` | right speaker with one sound wave |  |
| 🕪 | `\u{1F56A}` | right speaker with three sound waves |  |
| 🕫 | `\u{1F56B}` | bullhorn |  |
| 🕬 | `\u{1F56C}` | bullhorn with sound waves |  |
| 🕭 | `\u{1F56D}` | ringing bell |  |
| 🕮 | `\u{1F56E}` | book |  |
| 🕱 | `\u{1F571}` | black skull and crossbones |  |
| 🕲 | `\u{1F572}` | no piracy |  |
| 🕻 | `\u{1F57B}` | left hand telephone receiver |  |
| 🕼 | `\u{1F57C}` | telephone receiver with page |  |
| 🕽 | `\u{1F57D}` | right hand telephone receiver |  |
| 🕾 | `\u{1F57E}` | white touchtone telephone |  |
| 🕿 | `\u{1F57F}` | black touchtone telephone |  |
| 🖀 | `\u{1F580}` | telephone on top of modem |  |
| 🖁 | `\u{1F581}` | clamshell mobile phone |  |
| 🖂 | `\u{1F582}` | back of envelope |  |
| 🖃 | `\u{1F583}` | stamped envelope |  |
| 🖄 | `\u{1F584}` | envelope with lightning |  |
| 🖅 | `\u{1F585}` | flying envelope |  |
| 🖆 | `\u{1F586}` | pen over stamped envelope |  |
| 🖈 | `\u{1F588}` | black pushpin |  |
| 🖉 | `\u{1F589}` | lower left pencil |  |
| 🖎 | `\u{1F58E}` | left writing hand |  |
| 🖏 | `\u{1F58F}` | turned ok hand sign |  |
| 🖑 | `\u{1F591}` | reversed raised hand with fingers splayed |  |
| 🖒 | `\u{1F592}` | reversed thumbs up sign |  |
| 🖓 | `\u{1F593}` | reversed thumbs down sign |  |
| 🖔 | `\u{1F594}` | reversed victory hand |  |
| 🖗 | `\u{1F597}` | white down pointing left hand index |  |
| 🖘 | `\u{1F598}` | sideways white left pointing index |  |
| 🖙 | `\u{1F599}` | sideways white right pointing index |  |
| 🖚 | `\u{1F59A}` | sideways black left pointing index |  |
| 🖛 | `\u{1F59B}` | sideways black right pointing index |  |
| 🖜 | `\u{1F59C}` | black left pointing backhand index |  |
| 🖝 | `\u{1F59D}` | black right pointing backhand index |  |
| 🖞 | `\u{1F59E}` | sideways white up pointing index |  |
| 🖟 | `\u{1F59F}` | sideways white down pointing index |  |
| 🖠 | `\u{1F5A0}` | sideways black up pointing index |  |
| 🖡 | `\u{1F5A1}` | sideways black down pointing index |  |
| 🖢 | `\u{1F5A2}` | black up pointing backhand index |  |
| 🖣 | `\u{1F5A3}` | black down pointing backhand index |  |
| 🖦 | `\u{1F5A6}` | keyboard and mouse |  |
| 🖧 | `\u{1F5A7}` | three networked computers |  |
| 🖩 | `\u{1F5A9}` | pocket calculator |  |
| 🖪 | `\u{1F5AA}` | black hard shell floppy disk |  |
| 🖫 | `\u{1F5AB}` | white hard shell floppy disk |  |
| 🖬 | `\u{1F5AC}` | soft shell floppy disk |  |
| 🖭 | `\u{1F5AD}` | tape cartridge |  |
| 🖮 | `\u{1F5AE}` | wired keyboard |  |
| 🖯 | `\u{1F5AF}` | one button mouse |  |
| 🖰 | `\u{1F5B0}` | two button mouse |  |
| 🖳 | `\u{1F5B3}` | old personal computer |  |
| 🖴 | `\u{1F5B4}` | hard disk |  |
| 🖵 | `\u{1F5B5}` | screen |  |
| 🖶 | `\u{1F5B6}` | printer icon |  |
| 🖷 | `\u{1F5B7}` | fax icon |  |
| 🖸 | `\u{1F5B8}` | optical disc icon |  |
| 🖹 | `\u{1F5B9}` | document with text |  |
| 🖺 | `\u{1F5BA}` | document with text and picture |  |
| 🖻 | `\u{1F5BB}` | document with picture |  |
| 🖽 | `\u{1F5BD}` | frame with tiles |  |
| 🖾 | `\u{1F5BE}` | frame with an x |  |
| 🖿 | `\u{1F5BF}` | black folder |  |
| 🗀 | `\u{1F5C0}` | folder |  |
| 🗁 | `\u{1F5C1}` | open folder |  |
| 🗅 | `\u{1F5C5}` | empty note |  |
| 🗆 | `\u{1F5C6}` | empty note page |  |
| 🗇 | `\u{1F5C7}` | empty note pad |  |
| 🗈 | `\u{1F5C8}` | note |  |
| 🗉 | `\u{1F5C9}` | note page |  |
| 🗊 | `\u{1F5CA}` | note pad |  |
| 🗋 | `\u{1F5CB}` | empty document |  |
| 🗌 | `\u{1F5CC}` | empty page |  |
| 🗍 | `\u{1F5CD}` | empty pages |  |
| 🗎 | `\u{1F5CE}` | document |  |
| 🗏 | `\u{1F5CF}` | page |  |
| 🗐 | `\u{1F5D0}` | pages |  |
| 🗔 | `\u{1F5D4}` | desktop window |  |
| 🗕 | `\u{1F5D5}` | minimize |  |
| 🗖 | `\u{1F5D6}` | maximize |  |
| 🗗 | `\u{1F5D7}` | overlap |  |
| 🗘 | `\u{1F5D8}` | clockwise right and left semicircle arrows |  |
| 🗙 | `\u{1F5D9}` | cancellation x |  |
| 🗚 | `\u{1F5DA}` | increase font size symbol |  |
| 🗛 | `\u{1F5DB}` | decrease font size symbol |  |
| 🗟 | `\u{1F5DF}` | page with circled text |  |
| 🗠 | `\u{1F5E0}` | stock chart |  |
| 🗢 | `\u{1F5E2}` | lips |  |
| 🗤 | `\u{1F5E4}` | three rays above |  |
| 🗥 | `\u{1F5E5}` | three rays below |  |
| 🗦 | `\u{1F5E6}` | three rays left |  |
| 🗧 | `\u{1F5E7}` | three rays right |  |
| 🗩 | `\u{1F5E9}` | right speech bubble |  |
| 🗪 | `\u{1F5EA}` | two speech bubbles |  |
| 🗫 | `\u{1F5EB}` | three speech bubbles |  |
| 🗬 | `\u{1F5EC}` | left thought bubble |  |
| 🗭 | `\u{1F5ED}` | right thought bubble |  |
| 🗮 | `\u{1F5EE}` | left anger bubble |  |
| 🗰 | `\u{1F5F0}` | mood bubble |  |
| 🗱 | `\u{1F5F1}` | lightning mood bubble |  |
| 🗲 | `\u{1F5F2}` | lightning mood |  |
| 🗴 | `\u{1F5F4}` | ballot script x |  |
| 🗵 | `\u{1F5F5}` | ballot box with script x |  |
| 🗶 | `\u{1F5F6}` | ballot bold script x |  |
| 🗷 | `\u{1F5F7}` | ballot box with bold script x |  |
| 🗸 | `\u{1F5F8}` | light check mark |  |
| 🗹 | `\u{1F5F9}` | ballot box with bold check |  |
| 🛆 | `\u{1F6C6}` | triangle with rounded corners |  |
| 🛇 | `\u{1F6C7}` | prohibited sign |  |
| 🛈 | `\u{1F6C8}` | circled information source |  |
| 🛉 | `\u{1F6C9}` | boys symbol |  |
| 🛊 | `\u{1F6CA}` | girls symbol |  |
| 🛓 | `\u{1F6D3}` | stupa |  |
| 🛔 | `\u{1F6D4}` | pagoda |  |
| 🛦 | `\u{1F6E6}` | up-pointing military airplane |  |
| 🛧 | `\u{1F6E7}` | up-pointing airplane |  |
| 🛨 | `\u{1F6E8}` | up-pointing small airplane |  |
| 🛪 | `\u{1F6EA}` | northeast-pointing airplane |  |
| 🛱 | `\u{1F6F1}` | oncoming fire engine |  |
| 🛲 | `\u{1F6F2}` | diesel locomotive |  |

</details>

## Travel and places

![Travel and places](symbols/travel-and-places.png)

```text
🌍 🌎 🌏 🌐 🗺 🗾 🧭 🏔 ⛰ 🌋 🗻 🏕 🏖 🏜 🏝 🏞
🏟 🏛 🏗 🧱 🪨 🪵 🛖 🏘 🏚 🏠 🏡 🏢 🏣 🏤 🏥 🏦
🏨 🏩 🏪 🏫 🏬 🏭 🏯 🏰 💒 🗼 🗽 ⛪ 🕌 🛕 🕍 ⛩
🕋 ⛲ ⛺ 🌁 🌃 🏙 🌄 🌅 🌆 🌇 🌉 ♨ 🎠 🛝 🎡 🎢
💈 🎪 🚂 🚃 🚄 🚅 🚆 🚇 🚈 🚉 🚊 🚝 🚞 🚋 🚌 🚍
🚎 🚐 🚑 🚒 🚓 🚔 🚕 🚖 🚗 🚘 🚙 🛻 🚚 🚛 🚜 🏎
🏍 🛵 🦽 🦼 🛺 🚲 🛴 🛹 🛼 🚏 🛣 🛤 🛢 ⛽ 🛞 🚨
🚥 🚦 🛑 🚧 ⚓ 🛟 ⛵ 🛶 🚤 🛳 ⛴ 🛥 🚢 ✈ 🛩 🛫
🛬 🪂 💺 🚁 🚟 🚠 🚡 🛰 🚀 🛸 🛎 🧳 ⌛ ⏳ ⌚ ⏰
⏱ ⏲ 🕰 🕛 🕧 🕐 🕜 🕑 🕝 🕒 🕞 🕓 🕟 🕔 🕠 🕕
🕡 🕖 🕢 🕗 🕣 🕘 🕤 🕙 🕥 🕚 🕦 🌑 🌒 🌓 🌔 🌕
🌖 🌗 🌘 🌙 🌚 🌛 🌜 🌡 ☀ 🌝 🌞 🪐 ⭐ 🌟 🌠 🌌
☁ ⛅ ⛈ 🌤 🌥 🌦 🌧 🌨 🌩 🌪 🌫 🌬 🌀 🌈 🌂 ☂
☔ ⛱ ⚡ ❄ ☃ ⛄ ☄ 🔥 💧 🌊
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| 🌍 | `\u{1F30D}` | globe showing Europe-Africa | Africa, earth, Europe, Europe-Africa, globe, showing, world |
| 🌎 | `\u{1F30E}` | globe showing Americas | Americas, earth, globe, showing, world |
| 🌏 | `\u{1F30F}` | globe showing Asia-Australia | Asia, Asia-Australia, Australia, earth, globe, showing, world |
| 🌐 | `\u{1F310}` | globe with meridians | earth, globe, internet, meridians, web, world, worldwide |
| 🗺 | `\u{1F5FA}` | world map | map, world |
| 🗾 | `\u{1F5FE}` | map of Japan | Japan, map |
| 🧭 | `\u{1F9ED}` | compass | direction, magnetic, navigation, orienteering |
| 🏔 | `\u{1F3D4}` | snow-capped mountain | cold, mountain, snow, snow-capped |
| ⛰ | `\u26F0` | mountain |  |
| 🌋 | `\u{1F30B}` | volcano | eruption, mountain, nature |
| 🗻 | `\u{1F5FB}` | mount fuji | fuji, mount, mountain, nature |
| 🏕 | `\u{1F3D5}` | camping |  |
| 🏖 | `\u{1F3D6}` | beach with umbrella | beach, umbrella |
| 🏜 | `\u{1F3DC}` | desert |  |
| 🏝 | `\u{1F3DD}` | desert island | desert, island |
| 🏞 | `\u{1F3DE}` | national park | national, park |
| 🏟 | `\u{1F3DF}` | stadium |  |
| 🏛 | `\u{1F3DB}` | classical building | building, classical |
| 🏗 | `\u{1F3D7}` | building construction | building, construction, crane |
| 🧱 | `\u{1F9F1}` | brick | bricks, clay, mortar, wall |
| 🪨 | `\u{1FAA8}` | rock | boulder, heavy, solid, stone, tough |
| 🪵 | `\u{1FAB5}` | wood | log, lumber, timber |
| 🛖 | `\u{1F6D6}` | hut | home, house, roundhouse, shelter, yurt |
| 🏘 | `\u{1F3D8}` | houses | house |
| 🏚 | `\u{1F3DA}` | derelict house | derelict, home, house |
| 🏠 | `\u{1F3E0}` | house | building, country, heart, home, ranch, settle, simple, suburban, suburbia, where |
| 🏡 | `\u{1F3E1}` | house with garden | building, country, garden, heart, home, house, ranch, settle, simple, suburban, suburbia, where |
| 🏢 | `\u{1F3E2}` | office building | building, city, cubical, job, office |
| 🏣 | `\u{1F3E3}` | Japanese post office | building, Japanese, office, post |
| 🏤 | `\u{1F3E4}` | post office | building, European, office, post |
| 🏥 | `\u{1F3E5}` | hospital | building, doctor, medicine |
| 🏦 | `\u{1F3E6}` | bank | building |
| 🏨 | `\u{1F3E8}` | hotel | building |
| 🏩 | `\u{1F3E9}` | love hotel | building, hotel, love |
| 🏪 | `\u{1F3EA}` | convenience store | 24, building, convenience, hours, store |
| 🏫 | `\u{1F3EB}` | school | building |
| 🏬 | `\u{1F3EC}` | department store | building, department, store |
| 🏭 | `\u{1F3ED}` | factory | building |
| 🏯 | `\u{1F3EF}` | Japanese castle | building, castle, Japanese |
| 🏰 | `\u{1F3F0}` | castle | building, European |
| 💒 | `\u{1F492}` | wedding | chapel, hitched, nuptials, romance |
| 🗼 | `\u{1F5FC}` | Tokyo tower | Tokyo, tower |
| 🗽 | `\u{1F5FD}` | Statue of Liberty | liberty, Liberty, new, ny, nyc, statue, Statue, york |
| ⛪ | `\u26EA` | church | bless, chapel, Christian, cross, religion |
| 🕌 | `\u{1F54C}` | mosque | islam, masjid, Muslim, religion |
| 🛕 | `\u{1F6D5}` | hindu temple | hindu, temple |
| 🕍 | `\u{1F54D}` | synagogue | Jew, Jewish, judaism, religion, temple |
| ⛩ | `\u26E9` | shinto shrine | religion, shinto, shrine |
| 🕋 | `\u{1F54B}` | kaaba | hajj, islam, Muslim, religion, umrah |
| ⛲ | `\u26F2` | fountain |  |
| ⛺ | `\u26FA` | tent | camping |
| 🌁 | `\u{1F301}` | foggy | fog |
| 🌃 | `\u{1F303}` | night with stars | night, star, stars |
| 🏙 | `\u{1F3D9}` | cityscape | city |
| 🌄 | `\u{1F304}` | sunrise over mountains | morning, mountains, over, sun, sunrise |
| 🌅 | `\u{1F305}` | sunrise | morning, nature, sun |
| 🌆 | `\u{1F306}` | cityscape at dusk | at, building, city, cityscape, dusk, evening, landscape, sun, sunset |
| 🌇 | `\u{1F307}` | sunset | building, dusk, sun |
| 🌉 | `\u{1F309}` | bridge at night | at, bridge, night |
| ♨ | `\u2668` | hot springs | hot, hotsprings, springs, steaming |
| 🎠 | `\u{1F3A0}` | carousel horse | carousel, entertainment, horse |
| 🛝 | `\u{1F6DD}` | playground slide | amusement, park, play, playground, playing, slide, sliding, theme |
| 🎡 | `\u{1F3A1}` | ferris wheel | amusement, ferris, park, theme, wheel |
| 🎢 | `\u{1F3A2}` | roller coaster | amusement, coaster, park, roller, theme |
| 💈 | `\u{1F488}` | barber pole | barber, cut, fresh, haircut, pole, shave |
| 🎪 | `\u{1F3AA}` | circus tent | circus, tent |
| 🚂 | `\u{1F682}` | locomotive | caboose, engine, railway, steam, train, trains, travel |
| 🚃 | `\u{1F683}` | railway car | car, electric, railway, train, tram, travel, trolleybus |
| 🚄 | `\u{1F684}` | high-speed train | high-speed, railway, shinkansen, speed, train |
| 🚅 | `\u{1F685}` | bullet train | bullet, high-speed, nose, railway, shinkansen, speed, train, travel |
| 🚆 | `\u{1F686}` | train | arrived, choo, railway |
| 🚇 | `\u{1F687}` | metro | subway, travel |
| 🚈 | `\u{1F688}` | light rail | arrived, light, monorail, rail, railway |
| 🚉 | `\u{1F689}` | station | railway, train |
| 🚊 | `\u{1F68A}` | tram | trolleybus |
| 🚝 | `\u{1F69D}` | monorail | vehicle |
| 🚞 | `\u{1F69E}` | mountain railway | car, mountain, railway, trip |
| 🚋 | `\u{1F68B}` | tram car | bus, car, tram, trolley, trolleybus |
| 🚌 | `\u{1F68C}` | bus | school, vehicle |
| 🚍 | `\u{1F68D}` | oncoming bus | bus, cars, oncoming |
| 🚎 | `\u{1F68E}` | trolleybus | bus, tram, trolley |
| 🚐 | `\u{1F690}` | minibus | bus, drive, van, vehicle |
| 🚑 | `\u{1F691}` | ambulance | emergency, vehicle |
| 🚒 | `\u{1F692}` | fire engine | engine, fire, truck |
| 🚓 | `\u{1F693}` | police car | 5–0, car, cops, patrol, police |
| 🚔 | `\u{1F694}` | oncoming police car | car, oncoming, police |
| 🚕 | `\u{1F695}` | taxi | cab, cabbie, car, drive, vehicle, yellow |
| 🚖 | `\u{1F696}` | oncoming taxi | cab, cabbie, cars, drove, hail, oncoming, taxi, yellow |
| 🚗 | `\u{1F697}` | automobile | car, driving, vehicle |
| 🚘 | `\u{1F698}` | oncoming automobile | automobile, car, cars, drove, oncoming, vehicle |
| 🚙 | `\u{1F699}` | sport utility vehicle | car, drive, recreational, sport, sportutility, utility, vehicle |
| 🛻 | `\u{1F6FB}` | pickup truck | automobile, car, flatbed, pick-up, pickup, transportation, truck |
| 🚚 | `\u{1F69A}` | delivery truck | car, delivery, drive, truck, vehicle |
| 🚛 | `\u{1F69B}` | articulated lorry | articulated, car, drive, lorry, move, semi, truck, vehicle |
| 🚜 | `\u{1F69C}` | tractor | vehicle |
| 🏎 | `\u{1F3CE}` | racing car | car, racing, zoom |
| 🏍 | `\u{1F3CD}` | motorcycle | racing |
| 🛵 | `\u{1F6F5}` | motor scooter | motor, scooter |
| 🦽 | `\u{1F9BD}` | manual wheelchair | accessibility, manual, wheelchair |
| 🦼 | `\u{1F9BC}` | motorized wheelchair | accessibility, motorized, wheelchair |
| 🛺 | `\u{1F6FA}` | auto rickshaw | auto, rickshaw, tuk |
| 🚲 | `\u{1F6B2}` | bicycle | bike, class, cycle, cycling, cyclist, gang, ride, spin, spinning |
| 🛴 | `\u{1F6F4}` | kick scooter | kick, scooter |
| 🛹 | `\u{1F6F9}` | skateboard | board, skate, skater, wheels |
| 🛼 | `\u{1F6FC}` | roller skate | blades, roller, skate, skates, sport |
| 🚏 | `\u{1F68F}` | bus stop | bus, busstop, stop |
| 🛣 | `\u{1F6E3}` | motorway | highway, road |
| 🛤 | `\u{1F6E4}` | railway track | railway, track, train |
| 🛢 | `\u{1F6E2}` | oil drum | drum, oil |
| ⛽ | `\u26FD` | fuel pump | diesel, fuel, fuelpump, gas, gasoline, pump, station |
| 🛞 | `\u{1F6DE}` | wheel | car, circle, tire, turn, vehicle |
| 🚨 | `\u{1F6A8}` | police car light | alarm, alert, beacon, car, emergency, light, police, revolving, siren |
| 🚥 | `\u{1F6A5}` | horizontal traffic light | horizontal, intersection, light, signal, stop, stoplight, traffic |
| 🚦 | `\u{1F6A6}` | vertical traffic light | drove, intersection, light, signal, stop, stoplight, traffic, vertical |
| 🛑 | `\u{1F6D1}` | stop sign | octagonal, sign, stop |
| 🚧 | `\u{1F6A7}` | construction | barrier |
| ⚓ | `\u2693` | anchor | ship, tool |
| 🛟 | `\u{1F6DF}` | ring buoy | buoy, float, life, lifesaver, preserver, rescue, ring, safety, save, saver, swim |
| ⛵ | `\u26F5` | sailboat | boat, resort, sailing, sea, yacht |
| 🛶 | `\u{1F6F6}` | canoe | boat |
| 🚤 | `\u{1F6A4}` | speedboat | billionaire, boat, lake, luxury, millionaire, summer, travel |
| 🛳 | `\u{1F6F3}` | passenger ship | passenger, ship |
| ⛴ | `\u26F4` | ferry | boat, passenger |
| 🛥 | `\u{1F6E5}` | motor boat | boat, motor, motorboat |
| 🚢 | `\u{1F6A2}` | ship | boat, passenger, travel |
| ✈ | `\u2708` | airplane | aeroplane, fly, flying, jet, plane, travel |
| 🛩 | `\u{1F6E9}` | small airplane | aeroplane, airplane, plane, small |
| 🛫 | `\u{1F6EB}` | airplane departure | aeroplane, airplane, check-in, departure, departures, plane |
| 🛬 | `\u{1F6EC}` | airplane arrival | aeroplane, airplane, arrival, arrivals, arriving, landing, plane |
| 🪂 | `\u{1FA82}` | parachute | hang-glide, parasail, skydive |
| 💺 | `\u{1F4BA}` | seat | chair |
| 🚁 | `\u{1F681}` | helicopter | copter, roflcopter, travel, vehicle |
| 🚟 | `\u{1F69F}` | suspension railway | railway, suspension |
| 🚠 | `\u{1F6A0}` | mountain cableway | cable, cableway, gondola, lift, mountain, ski |
| 🚡 | `\u{1F6A1}` | aerial tramway | aerial, cable, car, gondola, ropeway, tramway |
| 🛰 | `\u{1F6F0}` | satellite | space |
| 🚀 | `\u{1F680}` | rocket | launch, rockets, space, travel |
| 🛸 | `\u{1F6F8}` | flying saucer | aliens, extra, flying, saucer, terrestrial, UFO |
| 🛎 | `\u{1F6CE}` | bellhop bell | bell, bellhop, hotel |
| 🧳 | `\u{1F9F3}` | luggage | bag, packing, roller, suitcase, travel |
| ⌛ | `\u231B` | hourglass done | done, hourglass, sand, time, timer |
| ⏳ | `\u23F3` | hourglass not done | done, flowing, hourglass, hours, not, sand, timer, waiting, yolo |
| ⌚ | `\u231A` | watch | clock, time |
| ⏰ | `\u23F0` | alarm clock | alarm, clock, hours, hrs, late, time, waiting |
| ⏱ | `\u23F1` | stopwatch | clock, time |
| ⏲ | `\u23F2` | timer clock | clock, timer |
| 🕰 | `\u{1F570}` | mantelpiece clock | clock, mantelpiece, time |
| 🕛 | `\u{1F55B}` | twelve o’clock | 12, 12:00, clock, o’clock, time, twelve |
| 🕧 | `\u{1F567}` | twelve-thirty | 12, 12:30, 30, clock, thirty, time, twelve |
| 🕐 | `\u{1F550}` | one o’clock | 1, 1:00, clock, o’clock, one, time |
| 🕜 | `\u{1F55C}` | one-thirty | 1, 1:30, 30, clock, one, thirty, time |
| 🕑 | `\u{1F551}` | two o’clock | 2, 2:00, clock, o’clock, time, two |
| 🕝 | `\u{1F55D}` | two-thirty | 2, 2:30, 30, clock, thirty, time, two |
| 🕒 | `\u{1F552}` | three o’clock | 3, 3:00, clock, o’clock, three, time |
| 🕞 | `\u{1F55E}` | three-thirty | 3, 3:30, 30, clock, thirty, three, time |
| 🕓 | `\u{1F553}` | four o’clock | 4, 4:00, clock, four, o’clock, time |
| 🕟 | `\u{1F55F}` | four-thirty | 30, 4, 4:30, clock, four, thirty, time |
| 🕔 | `\u{1F554}` | five o’clock | 5, 5:00, clock, five, o’clock, time |
| 🕠 | `\u{1F560}` | five-thirty | 30, 5, 5:30, clock, five, thirty, time |
| 🕕 | `\u{1F555}` | six o’clock | 6, 6:00, clock, o’clock, six, time |
| 🕡 | `\u{1F561}` | six-thirty | 30, 6, 6:30, clock, six, thirty |
| 🕖 | `\u{1F556}` | seven o’clock | 0, 7, 7:00, clock, o’clock, seven |
| 🕢 | `\u{1F562}` | seven-thirty | 30, 7, 7:30, clock, seven, thirty |
| 🕗 | `\u{1F557}` | eight o’clock | 8, 8:00, clock, eight, o’clock, time |
| 🕣 | `\u{1F563}` | eight-thirty | 30, 8, 8:30, clock, eight, thirty, time |
| 🕘 | `\u{1F558}` | nine o’clock | 9, 9:00, clock, nine, o’clock, time |
| 🕤 | `\u{1F564}` | nine-thirty | 30, 9, 9:30, clock, nine, thirty, time |
| 🕙 | `\u{1F559}` | ten o’clock | 0, 10, 10:00, clock, o’clock, ten |
| 🕥 | `\u{1F565}` | ten-thirty | 10, 10:30, 30, clock, ten, thirty, time |
| 🕚 | `\u{1F55A}` | eleven o’clock | 11, 11:00, clock, eleven, o’clock, time |
| 🕦 | `\u{1F566}` | eleven-thirty | 11, 11:30, 30, clock, eleven, thirty, time |
| 🌑 | `\u{1F311}` | new moon | dark, moon, new, space |
| 🌒 | `\u{1F312}` | waxing crescent moon | crescent, dreams, moon, space, waxing |
| 🌓 | `\u{1F313}` | first quarter moon | first, moon, quarter, space |
| 🌔 | `\u{1F314}` | waxing gibbous moon | gibbous, moon, space, waxing |
| 🌕 | `\u{1F315}` | full moon | full, moon, space |
| 🌖 | `\u{1F316}` | waning gibbous moon | gibbous, moon, space, waning |
| 🌗 | `\u{1F317}` | last quarter moon | last, moon, quarter, space |
| 🌘 | `\u{1F318}` | waning crescent moon | crescent, moon, space, waning |
| 🌙 | `\u{1F319}` | crescent moon | crescent, moon, ramadan, space |
| 🌚 | `\u{1F31A}` | new moon face | face, moon, new, space |
| 🌛 | `\u{1F31B}` | first quarter moon face | face, first, moon, quarter, space |
| 🌜 | `\u{1F31C}` | last quarter moon face | dreams, face, last, moon, quarter |
| 🌡 | `\u{1F321}` | thermometer | weather |
| ☀ | `\u2600` | sun | bright, rays, space, sunny, weather |
| 🌝 | `\u{1F31D}` | full moon face | bright, face, full, moon |
| 🌞 | `\u{1F31E}` | sun with face | beach, bright, day, face, heat, shine, sun, sunny, sunshine, weather |
| 🪐 | `\u{1FA90}` | ringed planet | planet, ringed, saturn, saturnine |
| ⭐ | `\u2B50` | star | astronomy, medium, stars, white |
| 🌟 | `\u{1F31F}` | glowing star | glittery, glow, glowing, night, shining, sparkle, star, win |
| 🌠 | `\u{1F320}` | shooting star | falling, night, shooting, space, star |
| 🌌 | `\u{1F30C}` | milky way | milky, space, way |
| ☁ | `\u2601` | cloud | weather |
| ⛅ | `\u26C5` | sun behind cloud | behind, cloud, cloudy, sun, weather |
| ⛈ | `\u26C8` | cloud with lightning and rain | cloud, lightning, rain, thunder, thunderstorm |
| 🌤 | `\u{1F324}` | sun behind small cloud | behind, cloud, sun, weather |
| 🌥 | `\u{1F325}` | sun behind large cloud | behind, cloud, sun, weather |
| 🌦 | `\u{1F326}` | sun behind rain cloud | behind, cloud, rain, sun, weather |
| 🌧 | `\u{1F327}` | cloud with rain | cloud, rain, weather |
| 🌨 | `\u{1F328}` | cloud with snow | cloud, cold, snow, weather |
| 🌩 | `\u{1F329}` | cloud with lightning | cloud, lightning, weather |
| 🌪 | `\u{1F32A}` | tornado | cloud, weather, whirlwind |
| 🌫 | `\u{1F32B}` | fog | cloud, weather |
| 🌬 | `\u{1F32C}` | wind face | blow, cloud, face, wind |
| 🌀 | `\u{1F300}` | cyclone | dizzy, hurricane, twister, typhoon, weather |
| 🌈 | `\u{1F308}` | rainbow | gay, genderqueer, glbt, glbtq, lesbian, lgbt, lgbtq, lgbtqia, nature, pride, queer, rain, trans, transgender, weather |
| 🌂 | `\u{1F302}` | closed umbrella | closed, clothing, rain, umbrella |
| ☂ | `\u2602` | umbrella | clothing, rain |
| ☔ | `\u2614` | umbrella with rain drops | clothing, drop, drops, rain, umbrella, weather |
| ⛱ | `\u26F1` | umbrella on ground | ground, rain, sun, umbrella |
| ⚡ | `\u26A1` | high voltage | danger, electric, electricity, high, lightning, nature, thunder, thunderbolt, voltage, zap |
| ❄ | `\u2744` | snowflake | cold, snow, weather |
| ☃ | `\u2603` | snowman | cold, man, snow |
| ⛄ | `\u26C4` | snowman without snow | cold, man, snow, snowman |
| ☄ | `\u2604` | comet | space |
| 🔥 | `\u{1F525}` | fire | af, burn, flame, hot, lit, litaf, tool |
| 💧 | `\u{1F4A7}` | droplet | cold, comic, drop, nature, sad, sweat, tear, water, weather |
| 🌊 | `\u{1F30A}` | water wave | nature, ocean, surf, surfer, surfing, water, wave |

</details>

## Activities

![Activities](symbols/activities.png)

```text
🎃 🎄 🎆 🎇 🧨 ✨ 🎈 🎉 🎊 🎋 🎍 🎎 🎏 🎐 🎑 🧧
🎀 🎁 🎗 🎟 🎫 🎖 🏆 🏅 🥇 🥈 🥉 ⚽ ⚾ 🥎 🏀 🏐
🏈 🏉 🎾 🥏 🎳 🏏 🏑 🏒 🥍 🏓 🏸 🥊 🥋 🥅 ⛳ ⛸
🎣 🤿 🎽 🎿 🛷 🥌 🎯 🪀 🪁 🔫 🎱 🔮 🪄 🎮 🕹 🎰
🎲 🧩 🧸 🪅 🪩 🪆 ♠ ♥ ♦ ♣ ♟ 🃏 🀄 🎴 🎭 🖼
🎨 🧵 🪡 🧶 🪢
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| 🎃 | `\u{1F383}` | jack-o-lantern | celebration, halloween, jack, lantern, pumpkin |
| 🎄 | `\u{1F384}` | Christmas tree | celebration, Christmas, tree |
| 🎆 | `\u{1F386}` | fireworks | boom, celebration, entertainment, yolo |
| 🎇 | `\u{1F387}` | sparkler | boom, celebration, fireworks, sparkle |
| 🧨 | `\u{1F9E8}` | firecracker | dynamite, explosive, fire, fireworks, light, pop, popping, spark |
| ✨ | `\u2728` | sparkles | *, magic, sparkle, star |
| 🎈 | `\u{1F388}` | balloon | birthday, celebrate, celebration |
| 🎉 | `\u{1F389}` | party popper | awesome, birthday, celebrate, celebration, excited, hooray, party, popper, tada, woohoo |
| 🎊 | `\u{1F38A}` | confetti ball | ball, celebrate, celebration, confetti, party, woohoo |
| 🎋 | `\u{1F38B}` | tanabata tree | banner, celebration, Japanese, tanabata, tree |
| 🎍 | `\u{1F38D}` | pine decoration | bamboo, celebration, decoration, Japanese, pine, plant |
| 🎎 | `\u{1F38E}` | Japanese dolls | celebration, doll, dolls, festival, Japanese |
| 🎏 | `\u{1F38F}` | carp streamer | carp, celebration, streamer |
| 🎐 | `\u{1F390}` | wind chime | bell, celebration, chime, wind |
| 🎑 | `\u{1F391}` | moon viewing ceremony | celebration, ceremony, moon, viewing |
| 🧧 | `\u{1F9E7}` | red envelope | envelope, gift, good, hóngbāo, lai, luck, money, red, see |
| 🎀 | `\u{1F380}` | ribbon | celebration |
| 🎁 | `\u{1F381}` | wrapped gift | birthday, bow, box, celebration, christmas, gift, present, surprise, wrapped |
| 🎗 | `\u{1F397}` | reminder ribbon | celebration, reminder, ribbon |
| 🎟 | `\u{1F39F}` | admission tickets | admission, ticket, tickets |
| 🎫 | `\u{1F3AB}` | ticket | admission, stub |
| 🎖 | `\u{1F396}` | military medal | award, celebration, medal, military |
| 🏆 | `\u{1F3C6}` | trophy | champion, champs, prize, slay, sport, victory, win, winning |
| 🏅 | `\u{1F3C5}` | sports medal | award, gold, medal, sports, winner |
| 🥇 | `\u{1F947}` | 1st place medal | 1st, first, gold, medal, place |
| 🥈 | `\u{1F948}` | 2nd place medal | 2nd, medal, place, second, silver |
| 🥉 | `\u{1F949}` | 3rd place medal | 3rd, bronze, medal, place, third |
| ⚽ | `\u26BD` | soccer ball | ball, football, futbol, soccer, sport |
| ⚾ | `\u26BE` | baseball | ball, sport |
| 🥎 | `\u{1F94E}` | softball | ball, glove, sports, underarm |
| 🏀 | `\u{1F3C0}` | basketball | ball, hoop, sport |
| 🏐 | `\u{1F3D0}` | volleyball | ball, game |
| 🏈 | `\u{1F3C8}` | american football | american, ball, bowl, football, sport, super |
| 🏉 | `\u{1F3C9}` | rugby football | ball, football, rugby, sport |
| 🎾 | `\u{1F3BE}` | tennis | ball, racquet, sport |
| 🥏 | `\u{1F94F}` | flying disc | disc, flying, ultimate |
| 🎳 | `\u{1F3B3}` | bowling | ball, game, sport, strike |
| 🏏 | `\u{1F3CF}` | cricket game | ball, bat, cricket, game |
| 🏑 | `\u{1F3D1}` | field hockey | ball, field, game, hockey, stick |
| 🏒 | `\u{1F3D2}` | ice hockey | game, hockey, ice, puck, stick |
| 🥍 | `\u{1F94D}` | lacrosse | ball, goal, sports, stick |
| 🏓 | `\u{1F3D3}` | ping pong | ball, bat, game, paddle, ping, pingpong, pong, table, tennis |
| 🏸 | `\u{1F3F8}` | badminton | birdie, game, racquet, shuttlecock |
| 🥊 | `\u{1F94A}` | boxing glove | boxing, glove |
| 🥋 | `\u{1F94B}` | martial arts uniform | arts, judo, karate, martial, taekwondo, uniform |
| 🥅 | `\u{1F945}` | goal net | goal, net |
| ⛳ | `\u26F3` | flag in hole | flag, golf, hole, sport |
| ⛸ | `\u26F8` | ice skate | ice, skate, skating |
| 🎣 | `\u{1F3A3}` | fishing pole | entertainment, fish, fishing, pole, sport |
| 🤿 | `\u{1F93F}` | diving mask | diving, mask, scuba, snorkeling |
| 🎽 | `\u{1F3BD}` | running shirt | athletics, running, sash, shirt |
| 🎿 | `\u{1F3BF}` | skis | ski, snow, sport |
| 🛷 | `\u{1F6F7}` | sled | luge, sledge, sleigh, snow, toboggan |
| 🥌 | `\u{1F94C}` | curling stone | curling, game, rock, stone |
| 🎯 | `\u{1F3AF}` | bullseye | bull, dart, direct, entertainment, game, hit, target |
| 🪀 | `\u{1FA80}` | yo-yo | fluctuate, toy |
| 🪁 | `\u{1FA81}` | kite | fly, soar |
| 🔫 | `\u{1F52B}` | water pistol | gun, handgun, pistol, revolver, tool, water, weapon |
| 🎱 | `\u{1F3B1}` | pool 8 ball | 8, 8ball, ball, billiard, eight, game, pool |
| 🔮 | `\u{1F52E}` | crystal ball | ball, crystal, fairy, fairytale, fantasy, fortune, future, magic, tale, tool |
| 🪄 | `\u{1FA84}` | magic wand | magic, magician, wand, witch, wizard |
| 🎮 | `\u{1F3AE}` | video game | controller, entertainment, game, video |
| 🕹 | `\u{1F579}` | joystick | game, video, videogame |
| 🎰 | `\u{1F3B0}` | slot machine | casino, gamble, gambling, game, machine, slot, slots |
| 🎲 | `\u{1F3B2}` | game die | dice, die, entertainment, game |
| 🧩 | `\u{1F9E9}` | puzzle piece | clue, interlocking, jigsaw, piece, puzzle |
| 🧸 | `\u{1F9F8}` | teddy bear | bear, plaything, plush, stuffed, teddy, toy |
| 🪅 | `\u{1FA85}` | piñata | candy, celebrate, celebration, cinco, de, festive, mayo, party, pinada, pinata |
| 🪩 | `\u{1FAA9}` | mirror ball | ball, dance, disco, glitter, mirror, party |
| 🪆 | `\u{1FA86}` | nesting dolls | babooshka, baboushka, babushka, doll, dolls, matryoshka, nesting, russia |
| ♠ | `\u2660` | spade suit | card, game, spade, suit |
| ♥ | `\u2665` | heart suit | card, emotion, game, heart, hearts, suit |
| ♦ | `\u2666` | diamond suit | card, diamond, game, suit |
| ♣ | `\u2663` | club suit | card, club, clubs, game, suit |
| ♟ | `\u265F` | chess pawn | chess, dupe, expendable, pawn |
| 🃏 | `\u{1F0CF}` | joker | card, game, wildcard |
| 🀄 | `\u{1F004}` | mahjong red dragon | dragon, game, mahjong, red |
| 🎴 | `\u{1F3B4}` | flower playing cards | card, cards, flower, game, Japanese, playing |
| 🎭 | `\u{1F3AD}` | performing arts | actor, actress, art, arts, entertainment, mask, performing, theater, theatre, thespian |
| 🖼 | `\u{1F5BC}` | framed picture | art, frame, framed, museum, painting, picture |
| 🎨 | `\u{1F3A8}` | artist palette | art, artist, artsy, arty, colorful, creative, entertainment, museum, painter, painting, palette |
| 🧵 | `\u{1F9F5}` | thread | needle, sewing, spool, string |
| 🪡 | `\u{1FAA1}` | sewing needle | embroidery, needle, sew, sewing, stitches, sutures, tailoring, thread |
| 🧶 | `\u{1F9F6}` | yarn | ball, crochet, knit |
| 🪢 | `\u{1FAA2}` | knot | cord, rope, tangled, tie, twine, twist |

</details>

## Animals and nature

![Animals and nature](symbols/animals-and-nature.png)

```text
🐵 🐒 🦍 🦧 🐶 🐕 🦮 🐩 🐺 🦊 🦝 🐱 🐈 🦁 🐯 🐅
🐆 🐴 🫎 🫏 🐎 🦄 🦓 🦌 🦬 🐮 🐂 🐃 🐄 🐷 🐖 🐗
🐽 🐏 🐑 🐐 🐪 🐫 🦙 🦒 🐘 🦣 🦏 🦛 🐭 🐁 🐀 🐹
🐰 🐇 🐿 🦫 🦔 🦇 🐻 🐨 🐼 🦥 🦦 🦨 🦘 🦡 🐾 🦃
🐔 🐓 🐣 🐤 🐥 🐦 🐧 🕊 🦅 🦆 🦢 🦉 🦤 🪶 🦩 🦚
🦜 🪽 🪿 🐸 🐊 🐢 🦎 🐍 🐲 🐉 🦕 🦖 🐳 🐋 🐬 🦭
🐟 🐠 🐡 🦈 🐙 🐚 🪸 🪼 🦀 🦞 🦐 🦑 🦪 🐌 🦋 🐛
🐜 🐝 🪲 🐞 🦗 🪳 🕷 🕸 🦂 🦟 🪰 🪱 🦠 💐 🌸 💮
🪷 🏵 🌹 🥀 🌺 🌻 🌼 🌷 🪻 🌱 🪴 🌲 🌳 🌴 🌵 🌾
🌿 ☘ 🍀 🍁 🍂 🍃 🪹 🪺 🍄
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| 🐵 | `\u{1F435}` | monkey face | animal, banana, face, monkey |
| 🐒 | `\u{1F412}` | monkey | animal, banana |
| 🦍 | `\u{1F98D}` | gorilla | animal |
| 🦧 | `\u{1F9A7}` | orangutan | animal, ape, monkey |
| 🐶 | `\u{1F436}` | dog face | adorbs, animal, dog, face, pet, puppies, puppy |
| 🐕 | `\u{1F415}` | dog | animal, animals, dogs, pet |
| 🦮 | `\u{1F9AE}` | guide dog | accessibility, animal, blind, dog, guide |
| 🐩 | `\u{1F429}` | poodle | animal, dog, fluffy |
| 🐺 | `\u{1F43A}` | wolf | animal, face |
| 🦊 | `\u{1F98A}` | fox | animal, face |
| 🦝 | `\u{1F99D}` | raccoon | animal, curious, sly |
| 🐱 | `\u{1F431}` | cat face | animal, cat, face, kitten, kitty, pet |
| 🐈 | `\u{1F408}` | cat | animal, animals, cats, kitten, pet |
| 🦁 | `\u{1F981}` | lion | alpha, animal, face, Leo, mane, order, rawr, roar, safari, strong, zodiac |
| 🐯 | `\u{1F42F}` | tiger face | animal, big, cat, face, predator, tiger |
| 🐅 | `\u{1F405}` | tiger | animal, big, cat, predator, zoo |
| 🐆 | `\u{1F406}` | leopard | animal, big, cat, predator, zoo |
| 🐴 | `\u{1F434}` | horse face | animal, dressage, equine, face, farm, horse, horses |
| 🫎 | `\u{1FACE}` | moose | alces, animal, antlers, elk, mammal |
| 🫏 | `\u{1FACF}` | donkey | animal, ass, burro, hinny, mammal, mule, stubborn |
| 🐎 | `\u{1F40E}` | horse | animal, equestrian, farm, racehorse, racing |
| 🦄 | `\u{1F984}` | unicorn | face |
| 🦓 | `\u{1F993}` | zebra | animal, stripe |
| 🦌 | `\u{1F98C}` | deer | animal |
| 🦬 | `\u{1F9AC}` | bison | animal, buffalo, herd, wisent |
| 🐮 | `\u{1F42E}` | cow face | animal, cow, face, farm, milk, moo |
| 🐂 | `\u{1F402}` | ox | animal, animals, bull, farm, Taurus, zodiac |
| 🐃 | `\u{1F403}` | water buffalo | animal, buffalo, water, zoo |
| 🐄 | `\u{1F404}` | cow | animal, animals, farm, milk, moo |
| 🐷 | `\u{1F437}` | pig face | animal, bacon, face, farm, pig, pork |
| 🐖 | `\u{1F416}` | pig | animal, bacon, farm, pork, sow |
| 🐗 | `\u{1F417}` | boar | animal, pig |
| 🐽 | `\u{1F43D}` | pig nose | animal, face, farm, nose, pig, smell, snout |
| 🐏 | `\u{1F40F}` | ram | animal, Aries, horns, male, sheep, zodiac, zoo |
| 🐑 | `\u{1F411}` | ewe | animal, baa, farm, female, fluffy, lamb, sheep, wool |
| 🐐 | `\u{1F410}` | goat | animal, Capricorn, farm, milk, zodiac |
| 🐪 | `\u{1F42A}` | camel | animal, desert, dromedary, hump, one |
| 🐫 | `\u{1F42B}` | two-hump camel | animal, bactrian, camel, desert, hump, two, two-hump |
| 🦙 | `\u{1F999}` | llama | alpaca, animal, guanaco, vicuña, wool |
| 🦒 | `\u{1F992}` | giraffe | animal, spots |
| 🐘 | `\u{1F418}` | elephant | animal |
| 🦣 | `\u{1F9A3}` | mammoth | animal, extinction, large, tusk, wooly |
| 🦏 | `\u{1F98F}` | rhinoceros | animal |
| 🦛 | `\u{1F99B}` | hippopotamus | animal, hippo |
| 🐭 | `\u{1F42D}` | mouse face | animal, face, mouse |
| 🐁 | `\u{1F401}` | mouse | animal, animals |
| 🐀 | `\u{1F400}` | rat | animal |
| 🐹 | `\u{1F439}` | hamster | animal, face, pet |
| 🐰 | `\u{1F430}` | rabbit face | animal, bunny, face, pet, rabbit |
| 🐇 | `\u{1F407}` | rabbit | animal, bunny, pet |
| 🐿 | `\u{1F43F}` | chipmunk | animal, squirrel |
| 🦫 | `\u{1F9AB}` | beaver | animal, dam, teeth |
| 🦔 | `\u{1F994}` | hedgehog | animal, spiny |
| 🦇 | `\u{1F987}` | bat | animal, vampire |
| 🐻 | `\u{1F43B}` | bear | animal, face, grizzly, growl, honey |
| 🐨 | `\u{1F428}` | koala | animal, australia, bear, down, face, marsupial, under |
| 🐼 | `\u{1F43C}` | panda | animal, bamboo, face |
| 🦥 | `\u{1F9A5}` | sloth | lazy, slow |
| 🦦 | `\u{1F9A6}` | otter | animal, fishing, playful |
| 🦨 | `\u{1F9A8}` | skunk | animal, stink |
| 🦘 | `\u{1F998}` | kangaroo | animal, joey, jump, marsupial |
| 🦡 | `\u{1F9A1}` | badger | animal, honey, pester |
| 🐾 | `\u{1F43E}` | paw prints | feet, paw, paws, print, prints |
| 🦃 | `\u{1F983}` | turkey | bird, gobble, thanksgiving |
| 🐔 | `\u{1F414}` | chicken | animal, bird, ornithology |
| 🐓 | `\u{1F413}` | rooster | animal, bird, ornithology |
| 🐣 | `\u{1F423}` | hatching chick | animal, baby, bird, chick, egg, hatching |
| 🐤 | `\u{1F424}` | baby chick | animal, baby, bird, chick, ornithology |
| 🐥 | `\u{1F425}` | front-facing baby chick | animal, baby, bird, chick, front-facing, newborn, ornithology |
| 🐦 | `\u{1F426}` | bird | animal, ornithology |
| 🐧 | `\u{1F427}` | penguin | animal, antarctica, bird, ornithology |
| 🕊 | `\u{1F54A}` | dove | bird, fly, ornithology, peace |
| 🦅 | `\u{1F985}` | eagle | animal, bird, ornithology |
| 🦆 | `\u{1F986}` | duck | animal, bird, ornithology |
| 🦢 | `\u{1F9A2}` | swan | animal, bird, cygnet, duckling, ornithology, ugly |
| 🦉 | `\u{1F989}` | owl | animal, bird, ornithology, wise |
| 🦤 | `\u{1F9A4}` | dodo | animal, bird, extinction, large, ornithology |
| 🪶 | `\u{1FAB6}` | feather | bird, flight, light, plumage |
| 🦩 | `\u{1F9A9}` | flamingo | animal, bird, flamboyant, ornithology, tropical |
| 🦚 | `\u{1F99A}` | peacock | animal, bird, colorful, ornithology, ostentatious, peahen, pretty, proud |
| 🦜 | `\u{1F99C}` | parrot | animal, bird, ornithology, pirate, talk |
| 🪽 | `\u{1FABD}` | wing | angelic, ascend, aviation, bird, fly, flying, heavenly, mythology, soar |
| 🪿 | `\u{1FABF}` | goose | animal, bird, duck, flock, fowl, gaggle, gander, geese, honk, ornithology, silly |
| 🐸 | `\u{1F438}` | frog | animal, face |
| 🐊 | `\u{1F40A}` | crocodile | animal, zoo |
| 🐢 | `\u{1F422}` | turtle | animal, terrapin, tortoise |
| 🦎 | `\u{1F98E}` | lizard | animal, reptile |
| 🐍 | `\u{1F40D}` | snake | animal, bearer, Ophiuchus, serpent, zodiac |
| 🐲 | `\u{1F432}` | dragon face | animal, dragon, face, fairy, fairytale, tale |
| 🐉 | `\u{1F409}` | dragon | animal, fairy, fairytale, knights, tale |
| 🦕 | `\u{1F995}` | sauropod | brachiosaurus, brontosaurus, dinosaur, diplodocus |
| 🦖 | `\u{1F996}` | T-Rex | dinosaur, Rex, T, Tyrannosaurus |
| 🐳 | `\u{1F433}` | spouting whale | animal, beach, face, ocean, spouting, whale |
| 🐋 | `\u{1F40B}` | whale | animal, beach, ocean |
| 🐬 | `\u{1F42C}` | dolphin | animal, beach, flipper, ocean |
| 🦭 | `\u{1F9AD}` | seal | animal, lion, ocean, sea |
| 🐟 | `\u{1F41F}` | fish | animal, dinner, fishes, fishing, Pisces, zodiac |
| 🐠 | `\u{1F420}` | tropical fish | animal, fish, fishes, tropical |
| 🐡 | `\u{1F421}` | blowfish | animal, fish |
| 🦈 | `\u{1F988}` | shark | animal, fish |
| 🐙 | `\u{1F419}` | octopus | animal, creature, ocean |
| 🐚 | `\u{1F41A}` | spiral shell | animal, beach, conch, sea, shell, spiral |
| 🪸 | `\u{1FAB8}` | coral | change, climate, ocean, reef, sea |
| 🪼 | `\u{1FABC}` | jellyfish | animal, aquarium, burn, invertebrate, jelly, life, marine, ocean, ouch, plankton, sea, sting, stinger, tentacles |
| 🦀 | `\u{1F980}` | crab | Cancer, zodiac |
| 🦞 | `\u{1F99E}` | lobster | animal, bisque, claws, seafood |
| 🦐 | `\u{1F990}` | shrimp | food, shellfish, small |
| 🦑 | `\u{1F991}` | squid | animal, food, mollusk |
| 🦪 | `\u{1F9AA}` | oyster | diving, pearl |
| 🐌 | `\u{1F40C}` | snail | animal, escargot, garden, nature, slug |
| 🦋 | `\u{1F98B}` | butterfly | insect, pretty |
| 🐛 | `\u{1F41B}` | bug | animal, garden, insect |
| 🐜 | `\u{1F41C}` | ant | animal, garden, insect |
| 🐝 | `\u{1F41D}` | honeybee | animal, bee, bumblebee, honey, insect, nature, spring |
| 🪲 | `\u{1FAB2}` | beetle | animal, bug, insect |
| 🐞 | `\u{1F41E}` | lady beetle | animal, beetle, garden, insect, lady, ladybird, ladybug, nature |
| 🦗 | `\u{1F997}` | cricket | animal, bug, grasshopper, insect, Orthoptera |
| 🪳 | `\u{1FAB3}` | cockroach | animal, insect, pest, roach |
| 🕷 | `\u{1F577}` | spider | animal, insect |
| 🕸 | `\u{1F578}` | spider web | spider, web |
| 🦂 | `\u{1F982}` | scorpion | Scorpio, Scorpius, zodiac |
| 🦟 | `\u{1F99F}` | mosquito | bite, disease, fever, insect, malaria, pest, virus |
| 🪰 | `\u{1FAB0}` | fly | animal, disease, insect, maggot, pest, rotting |
| 🪱 | `\u{1FAB1}` | worm | animal, annelid, earthworm, parasite |
| 🦠 | `\u{1F9A0}` | microbe | amoeba, bacteria, science, virus |
| 💐 | `\u{1F490}` | bouquet | anniversary, birthday, date, flower, love, plant, romance |
| 🌸 | `\u{1F338}` | cherry blossom | blossom, cherry, flower, plant, spring, springtime |
| 💮 | `\u{1F4AE}` | white flower | flower, white |
| 🪷 | `\u{1FAB7}` | lotus | beauty, Buddhism, calm, flower, Hinduism, peace, purity, serenity |
| 🏵 | `\u{1F3F5}` | rosette | plant |
| 🌹 | `\u{1F339}` | rose | beauty, elegant, flower, love, plant, red, valentine |
| 🥀 | `\u{1F940}` | wilted flower | dying, flower, wilted |
| 🌺 | `\u{1F33A}` | hibiscus | flower, plant |
| 🌻 | `\u{1F33B}` | sunflower | flower, outdoors, plant, sun |
| 🌼 | `\u{1F33C}` | blossom | buttercup, dandelion, flower, plant |
| 🌷 | `\u{1F337}` | tulip | blossom, flower, growth, plant |
| 🪻 | `\u{1FABB}` | hyacinth | bloom, bluebonnet, flower, indigo, lavender, lilac, lupine, plant, purple, shrub, snapdragon, spring, violet |
| 🌱 | `\u{1F331}` | seedling | plant, sapling, sprout, young |
| 🪴 | `\u{1FAB4}` | potted plant | decor, grow, house, nurturing, plant, pot, potted |
| 🌲 | `\u{1F332}` | evergreen tree | christmas, evergreen, forest, pine, tree |
| 🌳 | `\u{1F333}` | deciduous tree | deciduous, forest, green, habitat, shedding, tree |
| 🌴 | `\u{1F334}` | palm tree | beach, palm, plant, tree, tropical |
| 🌵 | `\u{1F335}` | cactus | desert, drought, nature, plant |
| 🌾 | `\u{1F33E}` | sheaf of rice | ear, grain, grains, plant, rice, sheaf |
| 🌿 | `\u{1F33F}` | herb | leaf, plant |
| ☘ | `\u2618` | shamrock | irish, plant |
| 🍀 | `\u{1F340}` | four leaf clover | 4, clover, four, four-leaf, irish, leaf, lucky, plant |
| 🍁 | `\u{1F341}` | maple leaf | falling, leaf, maple |
| 🍂 | `\u{1F342}` | fallen leaf | autumn, fall, fallen, falling, leaf |
| 🍃 | `\u{1F343}` | leaf fluttering in wind | blow, flutter, fluttering, leaf, wind |
| 🪹 | `\u{1FAB9}` | empty nest | branch, empty, home, nest, nesting |
| 🪺 | `\u{1FABA}` | nest with eggs | bird, branch, egg, eggs, nest, nesting |
| 🍄 | `\u{1F344}` | mushroom | fungus, toadstool |

</details>

## Food and drink

![Food and drink](symbols/food-and-drink.png)

```text
🍇 🍈 🍉 🍊 🍋 🍌 🍍 🥭 🍎 🍏 🍐 🍑 🍒 🍓 🫐 🥝
🍅 🫒 🥥 🥑 🍆 🥔 🥕 🌽 🌶 🫑 🥒 🥬 🥦 🧄 🧅 🥜
🫘 🌰 🫚 🫛 🍞 🥐 🥖 🫓 🥨 🥯 🥞 🧇 🧀 🍖 🍗 🥩
🥓 🍔 🍟 🍕 🌭 🥪 🌮 🌯 🫔 🥙 🧆 🥚 🍳 🥘 🍲 🫕
🥣 🥗 🍿 🧈 🧂 🥫 🍱 🍘 🍙 🍚 🍛 🍜 🍝 🍠 🍢 🍣
🍤 🍥 🥮 🍡 🥟 🥠 🥡 🍦 🍧 🍨 🍩 🍪 🎂 🍰 🧁 🥧
🍫 🍬 🍭 🍮 🍯 🍼 🥛 ☕ 🫖 🍵 🍶 🍾 🍷 🍸 🍹 🍺
🍻 🥂 🥃 🫗 🥤 🧋 🧃 🧉 🧊 🥢 🍽 🍴 🥄 🔪 🫙 🏺
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| 🍇 | `\u{1F347}` | grapes | Dionysus, fruit, grape |
| 🍈 | `\u{1F348}` | melon | cantaloupe, fruit |
| 🍉 | `\u{1F349}` | watermelon | fruit |
| 🍊 | `\u{1F34A}` | tangerine | c, citrus, fruit, nectarine, orange, vitamin |
| 🍋 | `\u{1F34B}` | lemon | citrus, fruit, sour |
| 🍌 | `\u{1F34C}` | banana | fruit, potassium |
| 🍍 | `\u{1F34D}` | pineapple | colada, fruit, pina, tropical |
| 🥭 | `\u{1F96D}` | mango | food, fruit, tropical |
| 🍎 | `\u{1F34E}` | red apple | apple, diet, food, fruit, health, red, ripe |
| 🍏 | `\u{1F34F}` | green apple | apple, fruit, green |
| 🍐 | `\u{1F350}` | pear | fruit |
| 🍑 | `\u{1F351}` | peach | fruit |
| 🍒 | `\u{1F352}` | cherries | berries, cherry, fruit, red |
| 🍓 | `\u{1F353}` | strawberry | berry, fruit |
| 🫐 | `\u{1FAD0}` | blueberries | berries, berry, bilberry, blue, blueberry, food, fruit |
| 🥝 | `\u{1F95D}` | kiwi fruit | food, fruit, kiwi |
| 🍅 | `\u{1F345}` | tomato | food, fruit, vegetable |
| 🫒 | `\u{1FAD2}` | olive | food |
| 🥥 | `\u{1F965}` | coconut | colada, palm, piña |
| 🥑 | `\u{1F951}` | avocado | food, fruit |
| 🍆 | `\u{1F346}` | eggplant | aubergine, vegetable |
| 🥔 | `\u{1F954}` | potato | food, vegetable |
| 🥕 | `\u{1F955}` | carrot | food, vegetable |
| 🌽 | `\u{1F33D}` | ear of corn | corn, crops, ear, farm, maize, maze |
| 🌶 | `\u{1F336}` | hot pepper | hot, pepper |
| 🫑 | `\u{1FAD1}` | bell pepper | bell, capsicum, food, pepper, vegetable |
| 🥒 | `\u{1F952}` | cucumber | food, pickle, vegetable |
| 🥬 | `\u{1F96C}` | leafy green | bok, burgers, cabbage, choy, green, kale, leafy, lettuce, salad |
| 🥦 | `\u{1F966}` | broccoli | cabbage, wild |
| 🧄 | `\u{1F9C4}` | garlic | flavoring |
| 🧅 | `\u{1F9C5}` | onion | flavoring |
| 🥜 | `\u{1F95C}` | peanuts | food, nut, peanut, vegetable |
| 🫘 | `\u{1FAD8}` | beans | food, kidney, legume, small |
| 🌰 | `\u{1F330}` | chestnut | almond, plant |
| 🫚 | `\u{1FADA}` | ginger root | beer, ginger, health, herb, natural, root, spice |
| 🫛 | `\u{1FADB}` | pea pod | beans, beanstalk, edamame, legume, pea, pod, soybean, vegetable, veggie |
| 🍞 | `\u{1F35E}` | bread | carbs, food, grain, loaf, restaurant, toast, wheat |
| 🥐 | `\u{1F950}` | croissant | bread, breakfast, crescent, food, french, roll |
| 🥖 | `\u{1F956}` | baguette bread | baguette, bread, food, french |
| 🫓 | `\u{1FAD3}` | flatbread | arepa, bread, food, gordita, lavash, naan, pita |
| 🥨 | `\u{1F968}` | pretzel | convoluted, twisted |
| 🥯 | `\u{1F96F}` | bagel | bakery, bread, breakfast, schmear |
| 🥞 | `\u{1F95E}` | pancakes | breakfast, crêpe, food, hotcake, pancake |
| 🧇 | `\u{1F9C7}` | waffle | breakfast, indecisive, iron |
| 🧀 | `\u{1F9C0}` | cheese wedge | cheese, wedge |
| 🍖 | `\u{1F356}` | meat on bone | bone, meat |
| 🍗 | `\u{1F357}` | poultry leg | bone, chicken, drumstick, hungry, leg, poultry, turkey |
| 🥩 | `\u{1F969}` | cut of meat | chop, cut, lambchop, meat, porkchop, red, steak |
| 🥓 | `\u{1F953}` | bacon | breakfast, food, meat |
| 🍔 | `\u{1F354}` | hamburger | burger, eat, fast, food, hungry |
| 🍟 | `\u{1F35F}` | french fries | fast, food, french, fries |
| 🍕 | `\u{1F355}` | pizza | cheese, food, hungry, pepperoni, slice |
| 🌭 | `\u{1F32D}` | hot dog | dog, frankfurter, hot, hotdog, sausage |
| 🥪 | `\u{1F96A}` | sandwich | bread |
| 🌮 | `\u{1F32E}` | taco | mexican |
| 🌯 | `\u{1F32F}` | burrito | mexican, wrap |
| 🫔 | `\u{1FAD4}` | tamale | food, mexican, pamonha, wrapped |
| 🥙 | `\u{1F959}` | stuffed flatbread | falafel, flatbread, food, gyro, kebab, stuffed |
| 🧆 | `\u{1F9C6}` | falafel | chickpea, meatball |
| 🥚 | `\u{1F95A}` | egg | breakfast, food |
| 🍳 | `\u{1F373}` | cooking | breakfast, easy, egg, fry, frying, over, pan, restaurant, side, sunny, up |
| 🥘 | `\u{1F958}` | shallow pan of food | casserole, food, paella, pan, shallow |
| 🍲 | `\u{1F372}` | pot of food | food, pot, soup, stew |
| 🫕 | `\u{1FAD5}` | fondue | cheese, chocolate, food, melted, pot, ski |
| 🥣 | `\u{1F963}` | bowl with spoon | bowl, breakfast, cereal, congee, oatmeal, porridge, spoon |
| 🥗 | `\u{1F957}` | green salad | food, green, salad |
| 🍿 | `\u{1F37F}` | popcorn | corn, movie, pop |
| 🧈 | `\u{1F9C8}` | butter | dairy |
| 🧂 | `\u{1F9C2}` | salt | condiment, flavor, mad, salty, shaker, taste, upset |
| 🥫 | `\u{1F96B}` | canned food | can, canned, food |
| 🍱 | `\u{1F371}` | bento box | bento, box, food |
| 🍘 | `\u{1F358}` | rice cracker | cracker, food, rice |
| 🍙 | `\u{1F359}` | rice ball | ball, food, Japanese, rice |
| 🍚 | `\u{1F35A}` | cooked rice | cooked, food, rice |
| 🍛 | `\u{1F35B}` | curry rice | curry, food, rice |
| 🍜 | `\u{1F35C}` | steaming bowl | bowl, chopsticks, food, noodle, pho, ramen, soup, steaming |
| 🍝 | `\u{1F35D}` | spaghetti | food, meatballs, pasta, restaurant |
| 🍠 | `\u{1F360}` | roasted sweet potato | food, potato, roasted, sweet |
| 🍢 | `\u{1F362}` | oden | food, kebab, restaurant, seafood, skewer, stick |
| 🍣 | `\u{1F363}` | sushi | food |
| 🍤 | `\u{1F364}` | fried shrimp | fried, prawn, shrimp, tempura |
| 🍥 | `\u{1F365}` | fish cake with swirl | cake, fish, food, pastry, restaurant, swirl |
| 🥮 | `\u{1F96E}` | moon cake | autumn, cake, festival, moon, yuèbǐng |
| 🍡 | `\u{1F361}` | dango | dessert, Japanese, skewer, stick, sweet |
| 🥟 | `\u{1F95F}` | dumpling | empanada, gyōza, jiaozi, pierogi, potsticker |
| 🥠 | `\u{1F960}` | fortune cookie | cookie, fortune, prophecy |
| 🥡 | `\u{1F961}` | takeout box | box, chopsticks, delivery, food, oyster, pail, takeout |
| 🍦 | `\u{1F366}` | soft ice cream | cream, dessert, food, ice, icecream, restaurant, serve, soft, sweet |
| 🍧 | `\u{1F367}` | shaved ice | dessert, ice, restaurant, shaved, sweet |
| 🍨 | `\u{1F368}` | ice cream | cream, dessert, food, ice, restaurant, sweet |
| 🍩 | `\u{1F369}` | doughnut | breakfast, dessert, donut, food, sweet |
| 🍪 | `\u{1F36A}` | cookie | chip, chocolate, dessert, sweet |
| 🎂 | `\u{1F382}` | birthday cake | bday, birthday, cake, celebration, dessert, happy, pastry, sweet |
| 🍰 | `\u{1F370}` | shortcake | cake, dessert, pastry, slice, sweet |
| 🧁 | `\u{1F9C1}` | cupcake | bakery, dessert, sprinkles, sugar, sweet, treat |
| 🥧 | `\u{1F967}` | pie | apple, filling, fruit, meat, pastry, pumpkin, slice |
| 🍫 | `\u{1F36B}` | chocolate bar | bar, candy, chocolate, dessert, halloween, sweet, tooth |
| 🍬 | `\u{1F36C}` | candy | cavities, dessert, halloween, restaurant, sweet, tooth, wrapper |
| 🍭 | `\u{1F36D}` | lollipop | candy, dessert, food, restaurant, sweet |
| 🍮 | `\u{1F36E}` | custard | dessert, pudding, sweet |
| 🍯 | `\u{1F36F}` | honey pot | barrel, bear, food, honey, honeypot, jar, pot, sweet |
| 🍼 | `\u{1F37C}` | baby bottle | babies, baby, birth, born, bottle, drink, infant, milk, newborn |
| 🥛 | `\u{1F95B}` | glass of milk | drink, glass, milk |
| ☕ | `\u2615` | hot beverage | beverage, cafe, caffeine, chai, coffee, drink, hot, morning, steaming, tea |
| 🫖 | `\u{1FAD6}` | teapot | brew, drink, food, pot, tea |
| 🍵 | `\u{1F375}` | teacup without handle | beverage, cup, drink, handle, oolong, tea, teacup |
| 🍶 | `\u{1F376}` | sake | bar, beverage, bottle, cup, drink, restaurant |
| 🍾 | `\u{1F37E}` | bottle with popping cork | bar, bottle, cork, drink, popping |
| 🍷 | `\u{1F377}` | wine glass | alcohol, bar, beverage, booze, club, drink, drinking, drinks, glass, restaurant, wine |
| 🍸 | `\u{1F378}` | cocktail glass | alcohol, bar, booze, club, cocktail, drink, drinking, drinks, glass, mad, martini, men |
| 🍹 | `\u{1F379}` | tropical drink | alcohol, bar, booze, club, cocktail, drink, drinking, drinks, drunk, mai, party, tai, tropical, tropics |
| 🍺 | `\u{1F37A}` | beer mug | alcohol, ale, bar, beer, booze, drink, drinking, drinks, mug, octoberfest, oktoberfest, pint, stein, summer |
| 🍻 | `\u{1F37B}` | clinking beer mugs | alcohol, bar, beer, booze, bottoms, cheers, clink, clinking, drinking, drinks, mugs |
| 🥂 | `\u{1F942}` | clinking glasses | celebrate, clink, clinking, drink, glass, glasses |
| 🥃 | `\u{1F943}` | tumbler glass | glass, liquor, scotch, shot, tumbler, whiskey, whisky |
| 🫗 | `\u{1FAD7}` | pouring liquid | accident, drink, empty, glass, liquid, oops, pour, pouring, spill, water |
| 🥤 | `\u{1F964}` | cup with straw | cup, drink, juice, malt, soda, soft, straw, water |
| 🧋 | `\u{1F9CB}` | bubble tea | boba, bubble, food, milk, pearl, tea |
| 🧃 | `\u{1F9C3}` | beverage box | beverage, box, juice, straw, sweet |
| 🧉 | `\u{1F9C9}` | mate | drink |
| 🧊 | `\u{1F9CA}` | ice | cold, cube, iceberg |
| 🥢 | `\u{1F962}` | chopsticks | hashi, jeotgarak, kuaizi |
| 🍽 | `\u{1F37D}` | fork and knife with plate | cooking, dinner, eat, fork, knife, plate |
| 🍴 | `\u{1F374}` | fork and knife | breakfast, breaky, cooking, cutlery, delicious, dinner, eat, feed, food, fork, hungry, knife, lunch, restaurant, yum, yummy |
| 🥄 | `\u{1F944}` | spoon | eat, tableware |
| 🔪 | `\u{1F52A}` | kitchen knife | chef, cooking, hocho, kitchen, knife, tool, weapon |
| 🫙 | `\u{1FAD9}` | jar | condiment, container, empty, nothing, sauce, store |
| 🏺 | `\u{1F3FA}` | amphora | Aquarius, cooking, drink, jug, tool, weapon, zodiac |

</details>

## Smileys and emotion

![Smileys and emotion](symbols/smileys-and-emotion.png)

```text
😀 😃 😄 😁 😆 😅 🤣 😂 🙂 🙃 🫠 😉 😊 😇 🥰 😍
🤩 😘 😗 ☺ 😚 😙 🥲 😋 😛 😜 🤪 😝 🤑 🤗 🤭 🫢
🫣 🤫 🤔 🫡 🤐 🤨 😐 😑 😶 🫥 😏 😒 🙄 😬 🤥 🫨
😌 😔 😪 🤤 😴 😷 🤒 🤕 🤢 🤮 🤧 🥵 🥶 🥴 😵 🤯
🤠 🥳 🥸 😎 🤓 🧐 😕 🫤 😟 🙁 ☹ 😮 😯 😲 😳 🥺
🥹 😦 😧 😨 😰 😥 😢 😭 😱 😖 😣 😞 😓 😩 😫 🥱
😤 😡 😠 🤬 😈 👿 💀 ☠ 💩 🤡 👹 👺 👻 👽 👾 🤖
😺 😸 😹 😻 😼 😽 🙀 😿 😾 🙈 🙉 🙊 💌 💘 💝 💖
💗 💓 💞 💕 💟 ❣ 💔 ❤ 🩷 🧡 💛 💚 💙 🩵 💜 🤎
🖤 🩶 🤍 💋 💯 💢 💥 💫 💦 💨 🕳 💬 🗨 🗯 💭 💤
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| 😀 | `\u{1F600}` | grinning face | cheerful, cheery, face, grin, grinning, happy, laugh, nice, smile, smiling, teeth |
| 😃 | `\u{1F603}` | grinning face with big eyes | awesome, big, eyes, face, grin, grinning, happy, mouth, open, smile, smiling, teeth, yay |
| 😄 | `\u{1F604}` | grinning face with smiling eyes | eye, eyes, face, grin, grinning, happy, laugh, lol, mouth, open, smile, smiling |
| 😁 | `\u{1F601}` | beaming face with smiling eyes | beaming, eye, eyes, face, grin, grinning, happy, nice, smile, smiling, teeth |
| 😆 | `\u{1F606}` | grinning squinting face | closed, eyes, face, grinning, haha, hahaha, happy, laugh, lol, mouth, open, rofl, smile, smiling, squinting |
| 😅 | `\u{1F605}` | grinning face with sweat | cold, dejected, excited, face, grinning, mouth, nervous, open, smile, smiling, stress, stressed, sweat |
| 🤣 | `\u{1F923}` | rolling on the floor laughing | crying, face, floor, funny, haha, happy, hehe, hilarious, joy, laugh, lmao, lol, rofl, roflmao, rolling, tear |
| 😂 | `\u{1F602}` | face with tears of joy | crying, face, feels, funny, haha, happy, hehe, hilarious, joy, laugh, lmao, lol, rofl, roflmao, tear |
| 🙂 | `\u{1F642}` | slightly smiling face | face, happy, slightly, smile, smiling |
| 🙃 | `\u{1F643}` | upside-down face | face, hehe, smile, upside-down |
| 🫠 | `\u{1FAE0}` | melting face | disappear, dissolve, embarrassed, face, haha, heat, hot, liquid, lol, melt, melting, sarcasm, sarcastic |
| 😉 | `\u{1F609}` | winking face | face, flirt, heartbreaker, sexy, slide, tease, wink, winking, winks |
| 😊 | `\u{1F60A}` | smiling face with smiling eyes | blush, eye, eyes, face, glad, satisfied, smile, smiling |
| 😇 | `\u{1F607}` | smiling face with halo | angel, angelic, angels, blessed, face, fairy, fairytale, fantasy, halo, happy, innocent, peaceful, smile, smiling, spirit, tale |
| 🥰 | `\u{1F970}` | smiling face with hearts | 3, adore, crush, face, heart, hearts, ily, love, romance, smile, smiling, you |
| 😍 | `\u{1F60D}` | smiling face with heart-eyes | 143, bae, eye, face, feels, heart-eyes, hearts, ily, kisses, love, romance, romantic, smile, xoxo |
| 🤩 | `\u{1F929}` | star-struck | excited, eyes, face, grinning, smile, star, starry-eyed, wow |
| 😘 | `\u{1F618}` | face blowing a kiss | adorbs, bae, blowing, face, flirt, heart, ily, kiss, love, lover, miss, muah, romantic, smooch, xoxo, you |
| 😗 | `\u{1F617}` | kissing face | 143, date, dating, face, flirt, ily, kiss, love, smooch, smooches, xoxo, you |
| ☺ | `\u263A` | smiling face | face, happy, outlined, relaxed, smile, smiling |
| 😚 | `\u{1F61A}` | kissing face with closed eyes | 143, bae, blush, closed, date, dating, eye, eyes, face, flirt, ily, kisses, kissing, smooches, xoxo |
| 😙 | `\u{1F619}` | kissing face with smiling eyes | 143, closed, date, dating, eye, eyes, face, flirt, ily, kiss, kisses, kissing, love, night, smile, smiling |
| 🥲 | `\u{1F972}` | smiling face with tear | face, glad, grateful, happy, joy, pain, proud, relieved, smile, smiley, smiling, tear, touched |
| 😋 | `\u{1F60B}` | face savoring food | delicious, eat, face, food, full, hungry, savor, smile, smiling, tasty, um, yum, yummy |
| 😛 | `\u{1F61B}` | face with tongue | awesome, cool, face, nice, party, stuck-out, sweet, tongue |
| 😜 | `\u{1F61C}` | winking face with tongue | crazy, epic, eye, face, funny, joke, loopy, nutty, party, stuck-out, tongue, wacky, weirdo, wink, winking, yolo |
| 🤪 | `\u{1F92A}` | zany face | crazy, eye, eyes, face, goofy, large, small, zany |
| 😝 | `\u{1F61D}` | squinting face with tongue | closed, eye, eyes, face, gross, horrible, omg, squinting, stuck-out, taste, tongue, whatever, yolo |
| 🤑 | `\u{1F911}` | money-mouth face | face, money, money-mouth, mouth, paid |
| 🤗 | `\u{1F917}` | smiling face with open hands | face, hands, hug, hugging, open, smiling |
| 🤭 | `\u{1F92D}` | face with hand over mouth | face, giggle, giggling, hand, mouth, oops, realization, secret, shock, sudden, surprise, whoops |
| 🫢 | `\u{1FAE2}` | face with open eyes and hand over mouth | amazement, awe, disbelief, embarrass, eyes, face, gasp, hand, mouth, omg, open, over, quiet, scared, shock, surprise |
| 🫣 | `\u{1FAE3}` | face with peeking eye | captivated, embarrass, eye, face, hide, hiding, peek, peeking, peep, scared, shy, stare |
| 🤫 | `\u{1F92B}` | shushing face | face, quiet, shh, shush, shushing |
| 🤔 | `\u{1F914}` | thinking face | chin, consider, face, hmm, ponder, pondering, thinking, wondering |
| 🫡 | `\u{1FAE1}` | saluting face | face, good, luck, ma’am, OK, respect, salute, saluting, sir, troops, yes |
| 🤐 | `\u{1F910}` | zipper-mouth face | face, keep, mouth, quiet, secret, shut, zip, zipper, zipper-mouth |
| 🤨 | `\u{1F928}` | face with raised eyebrow | disapproval, disbelief, distrust, emoji, eyebrow, face, hmm, mild, raised, skeptic, skeptical, skepticism, surprise, what |
| 😐 | `\u{1F610}` | neutral face | awkward, blank, deadpan, expressionless, face, fine, jealous, meh, neutral, oh, shade, straight, unamused, unhappy, unimpressed, whatever |
| 😑 | `\u{1F611}` | expressionless face | awkward, dead, expressionless, face, fine, inexpressive, jealous, meh, not, oh, omg, straight, uh, unhappy, unimpressed, whatever |
| 😶 | `\u{1F636}` | face without mouth | awkward, blank, expressionless, face, mouth, mouthless, mute, quiet, secret, silence, silent, speechless |
| 🫥 | `\u{1FAE5}` | dotted line face | depressed, disappear, dotted, face, hidden, hide, introvert, invisible, line, meh, whatever, wtv |
| 😏 | `\u{1F60F}` | smirking face | boss, dapper, face, flirt, homie, kidding, leer, shade, slick, sly, smirk, smug, snicker, suave, suspicious, swag |
| 😒 | `\u{1F612}` | unamused face | ..., bored, face, fine, jealous, jel, jelly, pissed, smh, ugh, uhh, unamused, unhappy, weird, whatever |
| 🙄 | `\u{1F644}` | face with rolling eyes | eyeroll, eyes, face, rolling, shade, ugh, whatever |
| 😬 | `\u{1F62C}` | grimacing face | awk, awkward, dentist, face, grimace, grimacing, grinning, smile, smiling |
| 🤥 | `\u{1F925}` | lying face | face, liar, lie, lying, pinocchio |
| 🫨 | `\u{1FAE8}` | shaking face | crazy, daze, earthquake, face, omg, panic, shaking, shock, surprise, vibrate, whoa, wow |
| 😌 | `\u{1F60C}` | relieved face | calm, face, peace, relief, relieved, zen |
| 😔 | `\u{1F614}` | pensive face | awful, bored, dejected, died, disappointed, face, losing, lost, pensive, sad, sucks |
| 😪 | `\u{1F62A}` | sleepy face | crying, face, good, night, sad, sleep, sleeping, sleepy, tired |
| 🤤 | `\u{1F924}` | drooling face | drooling, face |
| 😴 | `\u{1F634}` | sleeping face | bed, bedtime, face, good, goodnight, nap, night, sleep, sleeping, tired, whatever, yawn, zzz |
| 😷 | `\u{1F637}` | face with medical mask | cold, dentist, dermatologist, doctor, dr, face, germs, mask, medical, medicine, sick |
| 🤒 | `\u{1F912}` | face with thermometer | face, ill, sick, thermometer |
| 🤕 | `\u{1F915}` | face with head-bandage | bandage, face, head-bandage, hurt, injury, ouch |
| 🤢 | `\u{1F922}` | nauseated face | face, gross, nasty, nauseated, sick, vomit |
| 🤮 | `\u{1F92E}` | face vomiting | barf, ew, face, gross, puke, sick, spew, throw, up, vomit, vomiting |
| 🤧 | `\u{1F927}` | sneezing face | face, fever, flu, gesundheit, sick, sneeze, sneezing |
| 🥵 | `\u{1F975}` | hot face | dying, face, feverish, heat, hot, panting, red-faced, stroke, sweating, tongue |
| 🥶 | `\u{1F976}` | cold face | blue, blue-faced, cold, face, freezing, frostbite, icicles, subzero, teeth |
| 🥴 | `\u{1F974}` | woozy face | dizzy, drunk, eyes, face, intoxicated, mouth, tipsy, uneven, wavy, woozy |
| 😵 | `\u{1F635}` | face with crossed-out eyes | crossed-out, dead, dizzy, eyes, face, feels, knocked, out, sick, tired |
| 🤯 | `\u{1F92F}` | exploding head | blown, explode, exploding, head, mind, mindblown, no, shocked, way |
| 🤠 | `\u{1F920}` | cowboy hat face | cowboy, cowgirl, face, hat |
| 🥳 | `\u{1F973}` | partying face | bday, birthday, celebrate, celebration, excited, face, happy, hat, hooray, horn, party, partying |
| 🥸 | `\u{1F978}` | disguised face | disguise, eyebrow, face, glasses, incognito, moustache, mustache, nose, person, spy, tache, tash |
| 😎 | `\u{1F60E}` | smiling face with sunglasses | awesome, beach, bright, bro, chilling, cool, face, rad, relaxed, shades, slay, smile, style, sunglasses, swag, win |
| 🤓 | `\u{1F913}` | nerd face | brainy, clever, expert, face, geek, gifted, glasses, intelligent, nerd, smart |
| 🧐 | `\u{1F9D0}` | face with monocle | classy, face, fancy, monocle, rich, stuffy, wealthy |
| 😕 | `\u{1F615}` | confused face | befuddled, confused, confusing, dunno, face, frown, hm, meh, not, sad, sorry, sure |
| 🫤 | `\u{1FAE4}` | face with diagonal mouth | confused, confusion, diagonal, disappointed, doubt, doubtful, face, frustrated, frustration, meh, mouth, skeptical, unsure, whatever, wtv |
| 😟 | `\u{1F61F}` | worried face | anxious, butterflies, face, nerves, nervous, sad, stress, stressed, surprised, worried, worry |
| 🙁 | `\u{1F641}` | slightly frowning face | face, frown, frowning, sad, slightly |
| ☹ | `\u2639` | frowning face | face, frown, frowning, sad |
| 😮 | `\u{1F62E}` | face with open mouth | believe, face, forgot, mouth, omg, open, shocked, surprised, sympathy, unbelievable, unreal, whoa, wow, you |
| 😯 | `\u{1F62F}` | hushed face | epic, face, hushed, omg, stunned, surprised, whoa, woah |
| 😲 | `\u{1F632}` | astonished face | astonished, cost, face, no, omg, shocked, totally, way |
| 😳 | `\u{1F633}` | flushed face | amazed, awkward, crazy, dazed, dead, disbelief, embarrassed, face, flushed, geez, heat, hot, impressed, jeez, what, wow |
| 🥺 | `\u{1F97A}` | pleading face | begging, big, eyes, face, mercy, not, pleading, please, pretty, puppy, sad, why |
| 🥹 | `\u{1F979}` | face holding back tears | admiration, aww, back, cry, embarrassed, face, feelings, grateful, gratitude, holding, joy, please, proud, resist, sad, tears |
| 😦 | `\u{1F626}` | frowning face with open mouth | caught, face, frown, frowning, guard, mouth, open, scared, scary, surprise, what, wow |
| 😧 | `\u{1F627}` | anguished face | anguished, face, forgot, scared, scary, stressed, surprise, unhappy, what, wow |
| 😨 | `\u{1F628}` | fearful face | afraid, anxious, blame, face, fear, fearful, scared, worried |
| 😰 | `\u{1F630}` | anxious face with sweat | anxious, blue, cold, eek, face, mouth, nervous, open, rushed, scared, sweat, yikes |
| 😥 | `\u{1F625}` | sad but relieved face | anxious, call, close, complicated, disappointed, face, not, relieved, sad, sweat, time, whew |
| 😢 | `\u{1F622}` | crying face | awful, cry, crying, face, feels, miss, sad, tear, triste, unhappy |
| 😭 | `\u{1F62D}` | loudly crying face | bawling, cry, crying, face, loudly, sad, sob, tear, tears, unhappy |
| 😱 | `\u{1F631}` | face screaming in fear | epic, face, fear, fearful, munch, scared, scream, screamer, screaming, shocked, surprised, woah |
| 😖 | `\u{1F616}` | confounded face | annoyed, confounded, confused, cringe, distraught, face, feels, frustrated, mad, sad |
| 😣 | `\u{1F623}` | persevering face | concentrate, concentration, face, focus, headache, persevere, persevering |
| 😞 | `\u{1F61E}` | disappointed face | awful, blame, dejected, disappointed, face, fail, losing, sad, unhappy |
| 😓 | `\u{1F613}` | downcast face with sweat | close, cold, downcast, face, feels, headache, nervous, sad, scared, sweat, yikes |
| 😩 | `\u{1F629}` | weary face | crying, face, fail, feels, hungry, mad, nooo, sad, sleepy, tired, unhappy, weary |
| 😫 | `\u{1F62B}` | tired face | cost, face, feels, nap, sad, sneeze, tired |
| 🥱 | `\u{1F971}` | yawning face | bedtime, bored, face, goodnight, nap, night, sleep, sleepy, tired, whatever, yawn, yawning, zzz |
| 😤 | `\u{1F624}` | face with steam from nose | anger, angry, face, feels, fume, fuming, furious, fury, mad, nose, steam, triumph, unhappy, won |
| 😡 | `\u{1F621}` | enraged face | anger, angry, enraged, face, feels, mad, maddening, pouting, rage, red, shade, unhappy, upset |
| 😠 | `\u{1F620}` | angry face | anger, angry, blame, face, feels, frustrated, mad, maddening, rage, shade, unhappy, upset |
| 🤬 | `\u{1F92C}` | face with symbols on mouth | censor, cursing, cussing, face, mad, mouth, pissed, swearing, symbols |
| 😈 | `\u{1F608}` | smiling face with horns | demon, devil, evil, face, fairy, fairytale, fantasy, horns, purple, shade, smile, smiling, tale |
| 👿 | `\u{1F47F}` | angry face with horns | angry, demon, devil, evil, face, fairy, fairytale, fantasy, horns, imp, mischievous, purple, shade, tale |
| 💀 | `\u{1F480}` | skull | body, dead, death, face, fairy, fairytale, i’m, lmao, monster, tale, yolo |
| ☠ | `\u2620` | skull and crossbones | bone, crossbones, dead, death, face, monster, skull |
| 💩 | `\u{1F4A9}` | pile of poo | bs, comic, doo, dung, face, fml, monster, pile, poo, poop, smelly, smh, stink, stinks, stinky, turd |
| 🤡 | `\u{1F921}` | clown face | clown, face |
| 👹 | `\u{1F479}` | ogre | creature, devil, face, fairy, fairytale, fantasy, mask, monster, scary, tale |
| 👺 | `\u{1F47A}` | goblin | angry, creature, face, fairy, fairytale, fantasy, mask, mean, monster, tale |
| 👻 | `\u{1F47B}` | ghost | boo, creature, excited, face, fairy, fairytale, fantasy, halloween, haunting, monster, scary, silly, tale |
| 👽 | `\u{1F47D}` | alien | creature, extraterrestrial, face, fairy, fairytale, fantasy, monster, space, tale, ufo |
| 👾 | `\u{1F47E}` | alien monster | alien, creature, extraterrestrial, face, fairy, fairytale, fantasy, game, gamer, games, monster, pixelated, space, tale, ufo |
| 🤖 | `\u{1F916}` | robot | face, monster |
| 😺 | `\u{1F63A}` | grinning cat | animal, cat, face, grinning, mouth, open, smile, smiling |
| 😸 | `\u{1F638}` | grinning cat with smiling eyes | animal, cat, eye, eyes, face, grin, grinning, smile, smiling |
| 😹 | `\u{1F639}` | cat with tears of joy | animal, cat, face, joy, laugh, laughing, lol, tear, tears |
| 😻 | `\u{1F63B}` | smiling cat with heart-eyes | animal, cat, eye, face, heart, heart-eyes, love, smile, smiling |
| 😼 | `\u{1F63C}` | cat with wry smile | animal, cat, face, ironic, smile, wry |
| 😽 | `\u{1F63D}` | kissing cat | animal, cat, closed, eye, eyes, face, kiss, kissing |
| 🙀 | `\u{1F640}` | weary cat | animal, cat, face, oh, surprised, weary |
| 😿 | `\u{1F63F}` | crying cat | animal, cat, cry, crying, face, sad, tear |
| 😾 | `\u{1F63E}` | pouting cat | animal, cat, face, pouting |
| 🙈 | `\u{1F648}` | see-no-evil monkey | embarrassed, evil, face, forbidden, forgot, gesture, hide, monkey, no, omg, prohibited, scared, secret, smh, watch |
| 🙉 | `\u{1F649}` | hear-no-evil monkey | animal, ears, evil, face, forbidden, gesture, hear, listen, monkey, no, not, prohibited, secret, shh, tmi |
| 🙊 | `\u{1F64A}` | speak-no-evil monkey | animal, evil, face, forbidden, gesture, monkey, no, not, oops, prohibited, quiet, secret, speak, stealth |
| 💌 | `\u{1F48C}` | love letter | heart, letter, love, mail, romance, valentine |
| 💘 | `\u{1F498}` | heart with arrow | 143, adorbs, arrow, cupid, date, emotion, heart, ily, love, romance, valentine |
| 💝 | `\u{1F49D}` | heart with ribbon | 143, anniversary, emotion, heart, ily, kisses, ribbon, valentine, xoxo |
| 💖 | `\u{1F496}` | sparkling heart | 143, emotion, excited, good, heart, ily, kisses, morning, night, sparkle, sparkling, xoxo |
| 💗 | `\u{1F497}` | growing heart | 143, emotion, excited, growing, heart, heartpulse, ily, kisses, muah, nervous, pulse, xoxo |
| 💓 | `\u{1F493}` | beating heart | 143, beating, cardio, emotion, heart, heartbeat, ily, love, pulsating, pulse |
| 💞 | `\u{1F49E}` | revolving hearts | 143, adorbs, anniversary, emotion, heart, hearts, revolving |
| 💕 | `\u{1F495}` | two hearts | 143, anniversary, date, dating, emotion, heart, hearts, ily, kisses, love, loving, two, xoxo |
| 💟 | `\u{1F49F}` | heart decoration | 143, decoration, emotion, heart, hearth, purple, white |
| ❣ | `\u2763` | heart exclamation | bang, exclamation, heart, heavy, mark, punctuation |
| 💔 | `\u{1F494}` | broken heart | break, broken, crushed, emotion, heart, heartbroken, lonely, sad |
| ❤ | `\u2764` | red heart | emotion, heart, love, red |
| 🩷 | `\u{1FA77}` | pink heart | 143, adorable, cute, emotion, heart, ily, like, love, pink, special, sweet |
| 🧡 | `\u{1F9E1}` | orange heart | 143, heart, orange |
| 💛 | `\u{1F49B}` | yellow heart | 143, cardiac, emotion, heart, ily, love, yellow |
| 💚 | `\u{1F49A}` | green heart | 143, emotion, green, heart, ily, love, romantic |
| 💙 | `\u{1F499}` | blue heart | 143, blue, emotion, heart, ily, love, romance |
| 🩵 | `\u{1FA75}` | light blue heart | 143, blue, cute, cyan, emotion, heart, ily, light, like, love, sky, special, teal |
| 💜 | `\u{1F49C}` | purple heart | 143, bestest, emotion, heart, ily, love, purple |
| 🤎 | `\u{1F90E}` | brown heart | 143, brown, heart |
| 🖤 | `\u{1F5A4}` | black heart | black, evil, heart, wicked |
| 🩶 | `\u{1FA76}` | grey heart | 143, emotion, gray, grey, heart, ily, love, silver, slate, special |
| 🤍 | `\u{1F90D}` | white heart | 143, heart, white |
| 💋 | `\u{1F48B}` | kiss mark | dating, emotion, heart, kiss, kissing, lips, mark, romance, sexy |
| 💯 | `\u{1F4AF}` | hundred points | 100, a+, agree, clearly, definitely, faithful, fleek, full, hundred, keep, perfect, point, score, TRUE, truth, yup |
| 💢 | `\u{1F4A2}` | anger symbol | anger, angry, comic, mad, symbol, upset |
| 💥 | `\u{1F4A5}` | collision | bomb, boom, collide, comic, explode |
| 💫 | `\u{1F4AB}` | dizzy | comic, shining, shooting, star, stars |
| 💦 | `\u{1F4A6}` | sweat droplets | comic, drip, droplet, droplets, drops, splashing, squirt, sweat, water, wet, work, workout |
| 💨 | `\u{1F4A8}` | dashing away | away, cloud, comic, dash, dashing, fart, fast, go, gone, gotta, running, smoke |
| 🕳 | `\u{1F573}` | hole |  |
| 💬 | `\u{1F4AC}` | speech balloon | balloon, bubble, comic, dialog, message, sms, speech, talk, text, typing |
| 🗨 | `\u{1F5E8}` | left speech bubble | balloon, bubble, dialog, left, speech |
| 🗯 | `\u{1F5EF}` | right anger bubble | anger, angry, balloon, bubble, mad, right |
| 💭 | `\u{1F4AD}` | thought balloon | balloon, bubble, cartoon, cloud, comic, daydream, decisions, dream, idea, invent, invention, realize, think, thoughts, wonder |
| 💤 | `\u{1F4A4}` | ZZZ | comic, good, goodnight, night, sleep, sleeping, sleepy, tired |

</details>

## People and body

![People and body](symbols/people-and-body.png)

```text
👋 🤚 🖐 ✋ 🖖 🫱 🫲 🫳 🫴 🫷 🫸 👌 🤌 🤏 ✌ 🤞
🫰 🤟 🤘 🤙 👈 👉 👆 🖕 👇 ☝ 🫵 👍 👎 ✊ 👊 🤛
🤜 👏 🙌 🫶 👐 🤲 🤝 🙏 ✍ 💅 🤳 💪 🦾 🦿 🦵 🦶
👂 🦻 👃 🧠 🫀 🫁 🦷 🦴 👀 👁 👅 👄 🫦 👶 🧒 👦
👧 🧑 👱 👨 🧔 👩 🧓 👴 👵 🙍 🙎 🙅 🙆 💁 🙋 🧏
🙇 🤦 🤷 👮 🕵 💂 🥷 👷 🫅 🤴 👸 👳 👲 🧕 🤵 👰
🤰 🫃 🫄 🤱 👼 🎅 🤶 🦸 🦹 🧙 🧚 🧛 🧜 🧝 🧞 🧟
🧌 💆 💇 🚶 🧍 🧎 🏃 💃 🕺 🕴 👯 🧖 🧗 🤺 🏇 ⛷
🏂 🏌 🏄 🚣 🏊 ⛹ 🏋 🚴 🚵 🤸 🤼 🤽 🤾 🤹 🧘 🛀
🛌 👭 👫 👬 💏 💑 🗣 👤 👥 🫂 👪 👣
```

<details>
<summary>Names and codes</summary>

| Symbol | Code | Name | Search words |
|---|---|---|---|
| 👋 | `\u{1F44B}` | waving hand | bye, cya, g2g, greetings, gtg, hand, hello, hey, hi, later, outtie, ttfn, ttyl, wave, yo, you |
| 🤚 | `\u{1F91A}` | raised back of hand | back, backhand, hand, raised |
| 🖐 | `\u{1F590}` | hand with fingers splayed | finger, fingers, hand, raised, splayed, stop |
| ✋ | `\u270B` | raised hand | 5, five, hand, high, raised, stop |
| 🖖 | `\u{1F596}` | vulcan salute | finger, hand, hands, salute, Vulcan |
| 🫱 | `\u{1FAF1}` | rightwards hand | hand, handshake, hold, reach, right, rightward, rightwards, shake |
| 🫲 | `\u{1FAF2}` | leftwards hand | hand, handshake, hold, left, leftward, leftwards, reach, shake |
| 🫳 | `\u{1FAF3}` | palm down hand | dismiss, down, drop, dropped, hand, palm, pick, shoo, up |
| 🫴 | `\u{1FAF4}` | palm up hand | beckon, catch, come, hand, hold, know, lift, me, offer, palm, tell |
| 🫷 | `\u{1FAF7}` | leftwards pushing hand | block, five, halt, hand, high, hold, leftward, leftwards, pause, push, pushing, refuse, slap, stop, wait |
| 🫸 | `\u{1FAF8}` | rightwards pushing hand | block, five, halt, hand, high, hold, pause, push, pushing, refuse, rightward, rightwards, slap, stop, wait |
| 👌 | `\u{1F44C}` | OK hand | awesome, bet, dope, fleek, fosho, got, gotcha, hand, legit, OK, okay, pinch, rad, sure, sweet, three |
| 🤌 | `\u{1F90C}` | pinched fingers | fingers, gesture, hand, hold, huh, interrogation, patience, pinched, relax, sarcastic, ugh, what, zip |
| 🤏 | `\u{1F90F}` | pinching hand | amount, bit, fingers, hand, little, pinching, small, sort |
| ✌ | `\u270C` | victory hand | hand, peace, v, victory |
| 🤞 | `\u{1F91E}` | crossed fingers | cross, crossed, finger, fingers, hand, luck |
| 🫰 | `\u{1FAF0}` | hand with index finger and thumb crossed | <3, crossed, expensive, finger, hand, heart, index, love, money, snap, thumb |
| 🤟 | `\u{1F91F}` | love-you gesture | fingers, gesture, hand, ILY, love, love-you, three, you |
| 🤘 | `\u{1F918}` | sign of the horns | finger, hand, horns, rock-on, sign |
| 🤙 | `\u{1F919}` | call me hand | call, hand, hang, loose, me, Shaka |
| 👈 | `\u{1F448}` | backhand index pointing left | backhand, finger, hand, index, left, point, pointing |
| 👉 | `\u{1F449}` | backhand index pointing right | backhand, finger, hand, index, point, pointing, right |
| 👆 | `\u{1F446}` | backhand index pointing up | backhand, finger, hand, index, point, pointing, up |
| 🖕 | `\u{1F595}` | middle finger | finger, hand, middle |
| 👇 | `\u{1F447}` | backhand index pointing down | backhand, down, finger, hand, index, point, pointing |
| ☝ | `\u261D` | index pointing up | finger, hand, index, point, pointing, this, up |
| 🫵 | `\u{1FAF5}` | index pointing at the viewer | at, finger, hand, index, pointing, poke, viewer, you |
| 👍 | `\u{1F44D}` | thumbs up | +1, good, hand, like, thumb, up, yes |
| 👎 | `\u{1F44E}` | thumbs down | -1, bad, dislike, down, good, hand, no, nope, thumb, thumbs |
| ✊ | `\u270A` | raised fist | clenched, fist, hand, punch, raised, solidarity |
| 👊 | `\u{1F44A}` | oncoming fist | absolutely, agree, boom, bro, bruh, bump, clenched, correct, fist, hand, knuckle, oncoming, pound, punch, rock, ttyl |
| 🤛 | `\u{1F91B}` | left-facing fist | fist, left-facing, leftwards |
| 🤜 | `\u{1F91C}` | right-facing fist | fist, right-facing, rightwards |
| 👏 | `\u{1F44F}` | clapping hands | applause, approval, awesome, clap, congrats, congratulations, excited, good, great, hand, homie, job, nice, prayed, well, yay |
| 🙌 | `\u{1F64C}` | raising hands | celebration, gesture, hand, hands, hooray, praise, raised, raising |
| 🫶 | `\u{1FAF6}` | heart hands | <3, hands, heart, love, you |
| 👐 | `\u{1F450}` | open hands | hand, hands, hug, jazz, open, swerve |
| 🤲 | `\u{1F932}` | palms up together | cupped, dua, hands, palms, pray, prayer, together, up, wish |
| 🤝 | `\u{1F91D}` | handshake | agreement, deal, hand, meeting, shake |
| 🙏 | `\u{1F64F}` | folded hands | appreciate, ask, beg, blessed, bow, cmon, five, folded, gesture, hand, high, please, pray, thanks, thx |
| ✍ | `\u270D` | writing hand | hand, write, writing |
| 💅 | `\u{1F485}` | nail polish | bored, care, cosmetics, done, makeup, manicure, nail, polish, whatever |
| 🤳 | `\u{1F933}` | selfie | camera, phone |
| 💪 | `\u{1F4AA}` | flexed biceps | arm, beast, bench, biceps, bodybuilder, bro, curls, flex, gains, gym, jacked, muscle, press, ripped, strong, weightlift |
| 🦾 | `\u{1F9BE}` | mechanical arm | accessibility, arm, mechanical, prosthetic |
| 🦿 | `\u{1F9BF}` | mechanical leg | accessibility, leg, mechanical, prosthetic |
| 🦵 | `\u{1F9B5}` | leg | bent, foot, kick, knee, limb |
| 🦶 | `\u{1F9B6}` | foot | ankle, feet, kick, stomp |
| 👂 | `\u{1F442}` | ear | body, ears, hear, hearing, listen, listening, sound |
| 🦻 | `\u{1F9BB}` | ear with hearing aid | accessibility, aid, ear, hard, hearing |
| 👃 | `\u{1F443}` | nose | body, noses, nosey, odor, smell, smells |
| 🧠 | `\u{1F9E0}` | brain | intelligent, smart |
| 🫀 | `\u{1FAC0}` | anatomical heart | anatomical, beat, cardiology, heart, heartbeat, organ, pulse, real, red |
| 🫁 | `\u{1FAC1}` | lungs | breath, breathe, exhalation, inhalation, lung, organ, respiration |
| 🦷 | `\u{1F9B7}` | tooth | dentist, pearly, teeth, white |
| 🦴 | `\u{1F9B4}` | bone | bones, dog, skeleton, wishbone |
| 👀 | `\u{1F440}` | eyes | body, eye, face, googly, look, looking, omg, peep, see, seeing |
| 👁 | `\u{1F441}` | eye | 1, body, one |
| 👅 | `\u{1F445}` | tongue | body, lick, slurp |
| 👄 | `\u{1F444}` | mouth | beauty, body, kiss, kissing, lips, lipstick |
| 🫦 | `\u{1FAE6}` | biting lip | anxious, bite, biting, fear, flirt, flirting, kiss, lip, lipstick, nervous, sexy, uncomfortable, worried, worry |
| 👶 | `\u{1F476}` | baby | babies, children, goo, infant, newborn, pregnant, young |
| 🧒 | `\u{1F9D2}` | child | bright-eyed, grandchild, kid, young, younger |
| 👦 | `\u{1F466}` | boy | bright-eyed, child, grandson, kid, son, young, younger |
| 👧 | `\u{1F467}` | girl | bright-eyed, child, daughter, granddaughter, kid, Virgo, young, younger, zodiac |
| 🧑 | `\u{1F9D1}` | person | adult |
| 👱 | `\u{1F471}` | person: blond hair | blond, blond-haired, human, person |
| 👨 | `\u{1F468}` | man | adult, bro |
| 🧔 | `\u{1F9D4}` | person: beard | beard, bearded, person, whiskers |
| 👩 | `\u{1F469}` | woman | adult, lady |
| 🧓 | `\u{1F9D3}` | older person | adult, elderly, grandparent, old, person, wise |
| 👴 | `\u{1F474}` | old man | adult, bald, elderly, gramps, grandfather, grandpa, man, old, wise |
| 👵 | `\u{1F475}` | old woman | adult, elderly, grandma, grandmother, granny, lady, old, wise, woman |
| 🙍 | `\u{1F64D}` | person frowning | annoyed, disappointed, disgruntled, disturbed, frown, frowning, frustrated, gesture, irritated, person, upset |
| 🙎 | `\u{1F64E}` | person pouting | disappointed, downtrodden, frown, grimace, person, pouting, scowl, sulk, upset, whine |
| 🙅 | `\u{1F645}` | person gesturing NO | forbidden, gesture, hand, NO, not, person, prohibit |
| 🙆 | `\u{1F646}` | person gesturing OK | exercise, gesture, gesturing, hand, OK, omg, person |
| 💁 | `\u{1F481}` | person tipping hand | fetch, flick, flip, gossip, hand, person, sarcasm, sarcastic, sassy, seriously, tipping, whatever |
| 🙋 | `\u{1F64B}` | person raising hand | gesture, hand, here, know, me, person, pick, question, raise, raising |
| 🧏 | `\u{1F9CF}` | deaf person | accessibility, deaf, ear, gesture, hear, person |
| 🙇 | `\u{1F647}` | person bowing | apology, ask, beg, bow, bowing, favor, forgive, gesture, meditate, meditation, person, pity, regret, sorry |
| 🤦 | `\u{1F926}` | person facepalming | again, bewilder, disbelief, exasperation, facepalm, no, not, oh, omg, person, shock, smh |
| 🤷 | `\u{1F937}` | person shrugging | doubt, dunno, guess, idk, ignorance, indifference, knows, maybe, person, shrug, shrugging, whatever, who |
| 👮 | `\u{1F46E}` | police officer | apprehend, arrest, citation, cop, law, officer, over, police, pulled, undercover |
| 🕵 | `\u{1F575}` | detective | sleuth, spy |
| 💂 | `\u{1F482}` | guard | buckingham, helmet, london, palace |
| 🥷 | `\u{1F977}` | ninja | assassin, fight, fighter, hidden, person, secret, skills, sly, soldier, stealth, war |
| 👷 | `\u{1F477}` | construction worker | build, construction, fix, hardhat, hat, man, person, rebuild, remodel, repair, work, worker |
| 🫅 | `\u{1FAC5}` | person with crown | crown, monarch, noble, person, regal, royal, royalty |
| 🤴 | `\u{1F934}` | prince | crown, fairy, fairytale, fantasy, king, royal, royalty, tale |
| 👸 | `\u{1F478}` | princess | crown, fairy, fairytale, fantasy, queen, royal, royalty, tale |
| 👳 | `\u{1F473}` | person wearing turban | person, turban, wearing |
| 👲 | `\u{1F472}` | person with skullcap | cap, Chinese, gua, guapi, hat, mao, person, pi, skullcap |
| 🧕 | `\u{1F9D5}` | woman with headscarf | bandana, head, headscarf, hijab, kerchief, mantilla, tichel, woman |
| 🤵 | `\u{1F935}` | person in tuxedo | formal, person, tuxedo, wedding |
| 👰 | `\u{1F470}` | person with veil | person, veil, wedding |
| 🤰 | `\u{1F930}` | pregnant woman | pregnant, woman |
| 🫃 | `\u{1FAC3}` | pregnant man | belly, bloated, full, man, overeat, pregnant |
| 🫄 | `\u{1FAC4}` | pregnant person | belly, bloated, full, overeat, person, pregnant, stuffed |
| 🤱 | `\u{1F931}` | breast-feeding | baby, breast, feeding, mom, mother, nursing, woman |
| 👼 | `\u{1F47C}` | baby angel | angel, baby, church, face, fairy, fairytale, fantasy, tale |
| 🎅 | `\u{1F385}` | Santa Claus | celebration, Christmas, claus, fairy, fantasy, father, holiday, merry, santa, tale, xmas |
| 🤶 | `\u{1F936}` | Mrs. Claus | celebration, Christmas, claus, fairy, fantasy, holiday, merry, mother, Mrs, santa, tale, xmas |
| 🦸 | `\u{1F9B8}` | superhero | good, hero, superpower |
| 🦹 | `\u{1F9B9}` | supervillain | bad, criminal, evil, superpower, villain |
| 🧙 | `\u{1F9D9}` | mage | fantasy, magic, play, sorcerer, sorceress, sorcery, spell, summon, witch, wizard |
| 🧚 | `\u{1F9DA}` | fairy | fairytale, fantasy, myth, person, pixie, tale, wings |
| 🧛 | `\u{1F9DB}` | vampire | blood, Dracula, fangs, halloween, scary, supernatural, teeth, undead |
| 🧜 | `\u{1F9DC}` | merperson | creature, fairytale, folklore, ocean, sea, siren, trident |
| 🧝 | `\u{1F9DD}` | elf | elves, enchantment, fantasy, folklore, magic, magical, myth |
| 🧞 | `\u{1F9DE}` | genie | djinn, fantasy, jinn, lamp, myth, rub, wishes |
| 🧟 | `\u{1F9DF}` | zombie | apocalypse, dead, halloween, horror, scary, undead, walking |
| 🧌 | `\u{1F9CC}` | troll | fairy, fantasy, monster, tale, trolling |
| 💆 | `\u{1F486}` | person getting massage | face, getting, headache, massage, person, relax, relaxing, salon, soothe, spa, tension, therapy, treatment |
| 💇 | `\u{1F487}` | person getting haircut | barber, beauty, chop, cosmetology, cut, groom, hair, haircut, parlor, person, shears, style |
| 🚶 | `\u{1F6B6}` | person walking | amble, gait, hike, man, pace, pedestrian, person, stride, stroll, walk, walking |
| 🧍 | `\u{1F9CD}` | person standing | person, stand, standing |
| 🧎 | `\u{1F9CE}` | person kneeling | kneel, kneeling, knees, person |
| 🏃 | `\u{1F3C3}` | person running | fast, hurry, marathon, move, person, quick, race, racing, run, rush, speed |
| 💃 | `\u{1F483}` | woman dancing | dance, dancer, dancing, elegant, festive, flair, flamenco, groove, let’s, salsa, tango, woman |
| 🕺 | `\u{1F57A}` | man dancing | dance, dancer, dancing, elegant, festive, flair, flamenco, groove, let’s, man, salsa, tango |
| 🕴 | `\u{1F574}` | person in suit levitating | business, levitating, person, suit |
| 👯 | `\u{1F46F}` | people with bunny ears | bestie, bff, bunny, counterpart, dancer, double, ear, identical, pair, party, partying, people, soulmate, twin, twinsies |
| 🧖 | `\u{1F9D6}` | person in steamy room | day, luxurious, pamper, person, relax, room, sauna, spa, steam, steambath, unwind |
| 🧗 | `\u{1F9D7}` | person climbing | climb, climber, climbing, mountain, person, rock, scale, up |
| 🤺 | `\u{1F93A}` | person fencing | fencer, fencing, person, sword |
| 🏇 | `\u{1F3C7}` | horse racing | horse, jockey, racehorse, racing, riding, sport |
| ⛷ | `\u26F7` | skier | ski, snow |
| 🏂 | `\u{1F3C2}` | snowboarder | ski, snow, snowboard, sport |
| 🏌 | `\u{1F3CC}` | person golfing | ball, birdie, caddy, driving, golf, golfing, green, person, pga, putt, range, tee |
| 🏄 | `\u{1F3C4}` | person surfing | beach, ocean, person, sport, surf, surfer, surfing, swell, waves |
| 🚣 | `\u{1F6A3}` | person rowing boat | boat, canoe, cruise, fishing, lake, oar, paddle, person, raft, river, row, rowboat, rowing |
| 🏊 | `\u{1F3CA}` | person swimming | freestyle, person, sport, swim, swimmer, swimming, triathlon |
| ⛹ | `\u26F9` | person bouncing ball | athletic, ball, basketball, bouncing, championship, dribble, net, person, player, throw |
| 🏋 | `\u{1F3CB}` | person lifting weights | barbell, bodybuilder, deadlift, lifter, lifting, person, powerlifting, weight, weightlifter, weights, workout |
| 🚴 | `\u{1F6B4}` | person biking | bicycle, bicyclist, bike, biking, cycle, cyclist, person, riding, sport |
| 🚵 | `\u{1F6B5}` | person mountain biking | bicycle, bicyclist, bike, biking, cycle, cyclist, mountain, person, riding, sport |
| 🤸 | `\u{1F938}` | person cartwheeling | active, cartwheel, cartwheeling, excited, flip, gymnastics, happy, person, somersault |
| 🤼 | `\u{1F93C}` | people wrestling | combat, duel, grapple, people, ring, tournament, wrestle, wrestling |
| 🤽 | `\u{1F93D}` | person playing water polo | person, playing, polo, sport, swimming, water, waterpolo |
| 🤾 | `\u{1F93E}` | person playing handball | athletics, ball, catch, chuck, handball, hurl, lob, person, pitch, playing, sport, throw, toss |
| 🤹 | `\u{1F939}` | person juggling | act, balance, balancing, handle, juggle, juggling, manage, multitask, person, skill |
| 🧘 | `\u{1F9D8}` | person in lotus position | cross, legged, legs, lotus, meditation, peace, person, position, relax, serenity, yoga, yogi, zen |
| 🛀 | `\u{1F6C0}` | person taking bath | bath, bathtub, person, taking, tub |
| 🛌 | `\u{1F6CC}` | person in bed | bed, bedtime, good, goodnight, hotel, nap, night, person, sleep, tired, zzz |
| 👭 | `\u{1F46D}` | women holding hands | bae, bestie, bff, couple, dating, flirt, friends, girls, hand, hold, sisters, twins, women |
| 👫 | `\u{1F46B}` | woman and man holding hands | bae, bestie, bff, couple, dating, flirt, friends, hand, hold, man, twins, woman |
| 👬 | `\u{1F46C}` | men holding hands | bae, bestie, bff, boys, brothers, couple, dating, flirt, friends, hand, hold, men, twins |
| 💏 | `\u{1F48F}` | kiss | anniversary, babe, bae, couple, date, dating, heart, love, mwah, person, romance, together, xoxo |
| 💑 | `\u{1F491}` | couple with heart | anniversary, babe, bae, couple, dating, heart, kiss, love, person, relationship, romance, together, you |
| 🗣 | `\u{1F5E3}` | speaking head | face, head, silhouette, speak, speaking |
| 👤 | `\u{1F464}` | bust in silhouette | bust, mysterious, shadow, silhouette |
| 👥 | `\u{1F465}` | busts in silhouette | bff, bust, busts, everyone, friend, friends, people, silhouette |
| 🫂 | `\u{1FAC2}` | people hugging | comfort, embrace, farewell, friendship, goodbye, hello, hug, hugging, love, people, thanks |
| 👪 | `\u{1F46A}` | family | child |
| 👣 | `\u{1F463}` | footprints | barefoot, clothing, footprint, omw, print, walk |

</details>
