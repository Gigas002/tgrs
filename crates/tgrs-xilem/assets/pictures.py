#!/usr/bin/env python3
"""Writes pictures.ttf beside it: a font with signs that are pictures, for the tests.

Needs fontTools. "a" is an outline; U+1F600 is a picture whose left half is red and whose right
half is empty; U+2764 is one in shades of gray; U+1F4A5 is one that can't be read. Pictures are
64 pixels wide and high, for an em of 64 pixels, and start 8 pixels after the sign does and
48 over its line.
"""

import pathlib
import struct
import zlib

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import newTable
from fontTools.ttLib.tables import C_B_D_T_, E_B_L_C_
from fontTools.ttLib.tables.BitmapGlyphMetrics import SmallGlyphMetrics

NAME = "tgrs Pictures"
SIDE = 64


def png(kind, row):
    def chunk(name, data):
        whole = name + data
        return struct.pack(">I", len(data)) + whole + struct.pack(">I", zlib.crc32(whole))

    head = struct.pack(">IIBBBBB", SIDE, SIDE, 8, kind, 0, 0, 0)
    data = zlib.compress((b"\0" + row) * SIDE, 9)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", data) + chunk(b"IEND", b"")


def square():
    pen = TTGlyphPen(None)
    pen.moveTo((100, 0))
    pen.lineTo((100, 500))
    pen.lineTo((600, 500))
    pen.lineTo((600, 0))
    pen.closePath()
    return pen.glyph()


half = SIDE // 2
pictures = {
    "red": png(6, b"\xff\0\0\xff" * half + b"\0\0\0\0" * half),
    "gray": png(0, b"\x80" * SIDE),
    "broken": b"\x89PNG\r\n\x1a\nand nothing else",
}
order = [".notdef", "a", *pictures]
font = FontBuilder(1000)
font.setupGlyphOrder(order)
font.setupCharacterMap({0x61: "a", 0x1F600: "red", 0x2764: "gray", 0x1F4A5: "broken"})
empty = TTGlyphPen(None).glyph()
font.setupGlyf({name: square() if name == "a" else empty for name in order})
font.setupHorizontalMetrics({name: (1250, 0) for name in order})
font.setupHorizontalHeader(ascent=950, descent=-250)
font.setupNameTable({"familyName": NAME, "styleName": "Regular"})
font.setupOS2(sTypoAscender=950, sTypoDescender=-250, usWinAscent=950, usWinDescent=250)
font.setupPost()

data = {}
for name, file in pictures.items():
    glyph = C_B_D_T_.cbdt_bitmap_format_17(b"", font.font)
    glyph.metrics = SmallGlyphMetrics()
    glyph.metrics.height = glyph.metrics.width = SIDE
    glyph.metrics.BearingX, glyph.metrics.BearingY = 8, 48
    glyph.metrics.Advance = 80
    glyph.imageData = file
    data[name] = glyph
cbdt = font.font["CBDT"] = newTable("CBDT")
cbdt.version, cbdt.strikeData = 3.0, [data]

index = E_B_L_C_.eblc_index_sub_table_1(b"", font.font)
index.names, index.indexFormat, index.imageFormat = list(pictures), 1, 17
index.firstGlyphIndex, index.lastGlyphIndex = 2, len(order) - 1
index.locations = [(0, 0)] * len(pictures)
strike = E_B_L_C_.Strike()
strike.indexSubTables = [index]
size = strike.bitmapSizeTable
size.colorRef = 0
PARTS = """ascender descender widthMax caretSlopeNumerator caretSlopeDenominator caretOffset
minOriginSB minAdvanceSB maxBeforeBL minAfterBL pad1 pad2""".split()
for side in ("hori", "vert"):
    line = E_B_L_C_.SbitLineMetrics()
    for part in PARTS:
        setattr(line, part, 0)
    setattr(size, side, line)
size.startGlyphIndex, size.endGlyphIndex = 2, len(order) - 1
size.ppemX = size.ppemY = SIDE
size.bitDepth, size.flags = 32, 1
cblc = font.font["CBLC"] = newTable("CBLC")
cblc.version, cblc.strikes = 3.0, [strike]

head = font.font["head"]
head.created = head.modified = 0
font.font.recalcTimestamp = False
font.save(pathlib.Path(__file__).with_name("pictures.ttf"))
