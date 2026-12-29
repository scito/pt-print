# SPDX-License-Identifier: GPL-3.0-only
"""Makes TestColor.ttf: U+1F50B only in color (COLR version 1), U+2713 as an outline (Q-218).

Usage: python3 tests/fixtures/fonts/make_test_color.py (needs fontTools)
"""

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables import otTables as ot
def box(x):
    p=TTGlyphPen(None);p.moveTo((x,0));p.lineTo((x,700));p.lineTo((x+500,700));p.lineTo((x+500,0));p.closePath();return p.glyph()
e=TTGlyphPen(None).glyph
f=FontBuilder(1000,isTTF=True)
f.setupGlyphOrder(['.notdef','space','color','plain','layer'])
f.setupCharacterMap({0x20:'space',0x1f50b:'color',0x2713:'plain'})
f.setupGlyf({'.notdef':box(50),'space':e(),'color':e(),'plain':box(50),'layer':box(50)})
f.setupHorizontalMetrics({g:(600,50) for g in ['.notdef','space','color','plain','layer']})
f.setupHorizontalHeader(ascent=800,descent=-200)
f.setupNameTable({'familyName':'Test Color','styleName':'Regular','copyright':'The pt-print contributors, GPL-3.0-only'})
f.setupOS2(sTypoAscender=800,sTypoDescender=-200)
f.setupPost()
f.setupCPAL([[(1,0,0,1)]])
f.setupCOLR({'color':{'Format':ot.PaintFormat.PaintGlyph,'Glyph':'layer','Paint':{'Format':ot.PaintFormat.PaintSolid,'PaletteIndex':0,'Alpha':1}}},version=1)
f.font['head'].created=f.font['head'].modified=0
f.font.recalcTimestamp=False
f.save('tests/fixtures/fonts/TestColor.ttf')
