#!/usr/bin/env python3
"""Writes dots.ttf beside it: a font in which every character is the same dot, for passwords.

Needs fontTools. The dot is a circle of its own, taken from no other font.
"""

import math
import pathlib

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib.tables._c_m_a_p import CmapSubtable

NAME = "tgrs Dots"
ADVANCE, MIDDLE, RADIUS = 480, 360, 150


def dot():
    def point(eighths, radius):
        turn = -math.tau / 8 * eighths
        x, y = radius * math.cos(turn), radius * math.sin(turn)
        return round(ADVANCE / 2 + x), round(MIDDLE + y)

    pen = TTGlyphPen(None)
    pen.moveTo(point(0, RADIUS))
    for i in range(8):
        corner = point(i + 0.5, RADIUS / math.cos(math.tau / 16))
        pen.qCurveTo(corner, point(i + 1, RADIUS))
    pen.closePath()
    return pen.glyph()


font = FontBuilder(1000)
font.setupGlyphOrder([".notdef", "dot"])
font.setupCharacterMap({0x2022: "dot"})
every = CmapSubtable.newSubtable(13)
every.platformID, every.platEncID, every.language = 3, 10, 0
every.cmap = dict.fromkeys(range(0x110000), "dot")
font.font["cmap"].tables = [every]
font.setupGlyf({".notdef": dot(), "dot": dot()})
font.setupHorizontalMetrics({name: (ADVANCE, ADVANCE // 2 - RADIUS) for name in (".notdef", "dot")})
font.setupHorizontalHeader(ascent=1069, descent=-293)
font.setupNameTable({"familyName": NAME, "styleName": "Regular"})
font.setupOS2(sTypoAscender=1069, sTypoDescender=-293, usWinAscent=1069, usWinDescent=293)
font.setupPost()
head = font.font["head"]
head.created = head.modified = 0
font.font.recalcTimestamp = False
font.save(pathlib.Path(__file__).with_name("dots.ttf"))
