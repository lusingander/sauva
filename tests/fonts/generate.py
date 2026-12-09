"""Regenerate the small, synthetic glyph fixtures with fontTools 4.69.1."""

from pathlib import Path

from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTCollection

ROOT = Path(__file__).parent


def polygon(*points):
    pen = TTGlyphPen(None)
    pen.moveTo(points[0])
    for point in points[1:]:
        pen.lineTo(point)
    pen.closePath()
    return pen.glyph()


def make_font(family="Sauva Outline", dotted_circle=True):
    empty = TTGlyphPen(None).glyph()
    glyphs = {
        ".notdef": polygon((50, 0), (550, 0), (550, 700), (50, 700)),
        "space": empty,
        "A": polygon((30, 0), (300, 730), (570, 0), (450, 0), (300, 430), (150, 0)),
        "overhang": polygon((-200, -220), (500, -220), (500, 850), (-200, 850)),
        "wide": polygon((0, 0), (6000, 0), (6000, 700), (0, 700)),
        "acute": polygon((-50, 750), (80, 900), (180, 900), (50, 750)),
        "garay": polygon((0, 0), (100, 0), (100, 700), (0, 700)),
        "garay.alt": polygon((0, 0), (500, 0), (500, 700), (0, 700)),
        "seal": polygon((0, 0), (700, 0), (700, 700), (0, 700)),
    }
    if dotted_circle:
        pen = TTGlyphPen(None)
        for x, y in [(100, 100), (300, 100), (500, 100), (100, 350), (500, 350), (100, 600), (300, 600), (500, 600)]:
            pen.moveTo((x - 35, y - 35))
            pen.lineTo((x + 35, y - 35))
            pen.lineTo((x + 35, y + 35))
            pen.lineTo((x - 35, y + 35))
            pen.closePath()
        glyphs["dottedcircle"] = pen.glyph()

    cmap = {
        0x20: "space", 0x41: "A", 0x42: "overhang", 0x57: "wide",
        0x301: "acute", 0x10D50: "garay", 0x1E4EC: "acute", 0x3D000: "seal",
    }
    if dotted_circle:
        cmap[0x25CC] = "dottedcircle"

    builder = FontBuilder(1000, isTTF=True)
    builder.setupGlyphOrder(list(glyphs))
    builder.setupCharacterMap(cmap)
    builder.setupGlyf(glyphs)
    builder.setupHorizontalMetrics({name: (0 if name == "acute" else 6000 if name == "wide" else 600, glyph.xMin if glyph.numberOfContours else 0) for name, glyph in glyphs.items()})
    builder.setupHorizontalHeader(ascent=950, descent=-250)
    builder.setupNameTable({
        "familyName": family, "styleName": "Regular", "uniqueFontIdentifier": family,
        "fullName": family, "psName": family.replace(" ", ""), "version": "Version 1.250",
    })
    builder.setupOS2(sTypoAscender=950, sTypoDescender=-250, usWinAscent=950, usWinDescent=250)
    builder.setupPost()
    builder.setupMaxp()
    font = builder.font
    font.recalcTimestamp = False
    font["head"].created = font["head"].modified = 2082844800
    features = """
        languagesystem DFLT dflt;
        languagesystem latn dflt;
        languagesystem gara dflt;
    """
    if dotted_circle:
        features += """
            markClass acute <anchor 0 750> @TOP;
            feature mark { pos base dottedcircle <anchor 300 750> mark @TOP; } mark;
        """
    features += """
        feature locl { script gara; sub garay by garay.alt; } locl;
    """
    addOpenTypeFeaturesFromString(font, features)
    return font


if __name__ == "__main__":
    make_font().save(ROOT / "outline.ttf")
    last_resort = make_font("Sauva Last Resort")
    last_resort["head"].flags |= 1 << 14
    last_resort.save(ROOT / "last-resort.ttf")
    collection = TTCollection()
    collection.fonts = [make_font("Sauva Partial", False), make_font()]
    collection.save(ROOT / "collection.ttc")
