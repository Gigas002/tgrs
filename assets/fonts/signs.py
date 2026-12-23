#!/usr/bin/env python3
"""Draws signs.ttf: the signs tgrs writes that common text fonts lack (needs fontTools).

    python3 assets/fonts/signs.py
"""

import math
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen


def check():
    """The tick of assets/icons/check.svg."""
    pen = TTGlyphPen(None)
    left, foot, tip, half = (70, 330), (240, 130), (570, 620), 38
    # The corner, on both sides of the line
    a = math.atan2(foot[1] - left[1], foot[0] - left[0])
    b = math.atan2(tip[1] - foot[1], tip[0] - foot[0])
    turn, long = (a + b) / 2, half / math.cos((b - a) / 2)

    def beside(point, angle, by):
        return round(point[0] - math.sin(angle) * by), round(point[1] + math.cos(angle) * by)

    pen.moveTo(beside(left, a, half))
    pen.lineTo(beside(foot, turn, long))
    pen.lineTo(beside(tip, b, half))
    pen.lineTo(beside(tip, b, -half))
    pen.lineTo(beside(foot, turn, -long))
    pen.lineTo(beside(left, a, -half))
    pen.closePath()
    return pen.glyph()


def star():
    """A star with four points."""
    pen = TTGlyphPen(None)
    middle, points = (400, 360), [(400, 720), (760, 360), (400, 0), (40, 360)]
    pen.moveTo(points[0])
    for point in points[1:] + points[:1]:
        pen.qCurveTo((middle[0] + (point[0] - middle[0]) // 12, middle[1]), point)
    pen.closePath()
    return pen.glyph()


glyphs = {".notdef": (TTGlyphPen(None).glyph(), 500), "check": (check(), 640), "star": (star(), 800)}
font = FontBuilder(1000, isTTF=True)
font.setupGlyphOrder(list(glyphs))
font.setupCharacterMap({ord("✓"): "check", ord("✦"): "star"})
font.setupGlyf({name: glyph for name, (glyph, _) in glyphs.items()})
left = font.font["glyf"]
font.setupHorizontalMetrics(
    {name: (wide, getattr(left[name], "xMin", 0) or 0) for name, (_, wide) in glyphs.items()}
)
font.setupHorizontalHeader(ascent=800, descent=-200)
font.setupNameTable({"familyName": "tgrs signs", "styleName": "Regular"})
font.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
font.setupPost(keepGlyphNames=False)
font.setupHead(unitsPerEm=1000, created=0, modified=0)
font.font.recalcTimestamp = False
font.save(Path(__file__).with_name("signs.ttf"))
