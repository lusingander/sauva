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


def make_font(family="Sauva Outline", dotted_circle=True, version="Version 1.250"):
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
        "spacingmark": polygon((50, 0), (150, 0), (150, 700), (50, 700)),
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
        0x20: "space", 0xAD: "A", 0x200D: "A", 0x41: "A", 0x42: "overhang", 0x57: "wide",
        0x301: "acute", 0x5B0: "acute", 0x903: "spacingmark", 0x20DD: "acute",
        0x10D50: "garay", 0x1E4EC: "acute", 0x3D000: "seal",
    }
    if dotted_circle:
        cmap[0x25CC] = "dottedcircle"

    builder = FontBuilder(1000, isTTF=True)
    builder.setupGlyphOrder(list(glyphs))
    builder.setupCharacterMap(cmap)
    builder.setupGlyf(glyphs)
    advances = {"acute": 0, "wide": 6000, "spacingmark": 200}
    builder.setupHorizontalMetrics({name: (advances.get(name, 600), glyph.xMin if glyph.numberOfContours else 0) for name, glyph in glyphs.items()})
    builder.setupHorizontalHeader(ascent=950, descent=-250)
    builder.setupNameTable({
        "familyName": family, "styleName": "Regular", "uniqueFontIdentifier": family,
        "fullName": family, "psName": family.replace(" ", ""), "version": version,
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


def make_color_font(version):
    from fontTools.colorLib.builder import buildCOLR, buildCPAL
    from fontTools.ttLib.tables.otTables import CompositeMode, PaintFormat

    font = make_font(f"Sauva COLR {version}")
    layers = {
        "color.left": polygon((0, 0), (300, 0), (300, 700), (0, 700)),
        "color.right": polygon((300, 0), (600, 0), (600, 700), (300, 700)),
        "color.context": polygon((0, 700), (600, 700), (600, 900), (0, 900)),
    }
    font.setGlyphOrder(font.getGlyphOrder() + list(layers))
    for name, glyph in layers.items():
        font["glyf"][name] = glyph
        glyph.recalcBounds(font["glyf"])
        font["hmtx"].metrics[name] = (600, glyph.xMin)
    font["CPAL"] = buildCPAL([[(1, 0, 0, 1), (0, 0, 1, 0.5)]])
    if version == 0:
        colors = {
            "A": [("color.left", 0), ("color.right", 1), ("color.context", 0xFFFF)],
            "overhang": [("color.context", 0xFFFF)],
        }
    else:
        def paint(name, index):
            return {"Format": PaintFormat.PaintGlyph, "Glyph": name,
                    "Paint": {"Format": PaintFormat.PaintSolid, "PaletteIndex": index, "Alpha": 1}}

        gradient = {"Format": PaintFormat.PaintGlyph, "Glyph": "color.left", "Paint": {
            "Format": PaintFormat.PaintLinearGradient,
            "ColorLine": {"Extend": 0, "ColorStop": [
                {"StopOffset": 0, "PaletteIndex": 0, "Alpha": 1},
                {"StopOffset": 1, "PaletteIndex": 1, "Alpha": 1},
            ]},
            "x0": 0, "y0": 0, "x1": 300, "y1": 0, "x2": 0, "y2": 700,
        }}
        colors = {
            "A": {"Format": PaintFormat.PaintColrLayers,
                  "Layers": [gradient, paint("color.right", 1), paint("color.context", 0xFFFF)]},
            "overhang": paint("color.context", 0xFFFF),
            "seal": {"Format": PaintFormat.PaintComposite,
                     "SourcePaint": paint("color.right", 0),
                     "BackdropPaint": paint("color.right", 0xFFFF),
                     "CompositeMode": CompositeMode.SRC_OUT},
            "space": {"Format": PaintFormat.PaintComposite,
                      "SourcePaint": paint("color.right", 0),
                      "BackdropPaint": paint("color.right", 0xFFFF),
                      "CompositeMode": CompositeMode.CLEAR},
        }
    font["COLR"] = buildCOLR(colors, version=version, glyphMap=font.getReverseGlyphMap())
    return font


def bitmap_pixels():
    # Opaque red on the left and translucent blue on the right.
    return bytes(channel for _ in range(8) for x in range(8)
                 for channel in ((255, 0, 0, 255) if x < 4 else (0, 0, 255, 128)))


def bitmap_png(pixels=None):
    import struct
    import zlib

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    pixels = bitmap_pixels() if pixels is None else pixels
    rows = b"".join(b"\0" + pixels[y * 32:(y + 1) * 32] for y in range(8))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 8, 8, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def make_bitmap_font(kind):
    import struct
    from fontTools.ttLib import newTable
    from fontTools.ttLib.tables.DefaultTable import DefaultTable
    from fontTools.ttLib.tables.sbixGlyph import Glyph
    from fontTools.ttLib.tables.sbixStrike import Strike

    font = make_font(f"Sauva {kind}")
    if kind != "cbdt-mask":
        font["glyf"]["A"] = TTGlyphPen(None).glyph()
    if kind.startswith("sbix"):
        table = newTable("sbix")
        strike = Strike(ppem=16)
        strike.glyphs["A"] = Glyph(glyphName="A", originOffsetX=-2, originOffsetY=-3,
                                    graphicType="png ", imageData=bitmap_png())
        if kind == "sbix-dupe":
            font["glyf"]["overhang"] = TTGlyphPen(None).glyph()
            font["glyf"]["wide"] = TTGlyphPen(None).glyph()
            strike.glyphs["overhang"] = Glyph(glyphName="overhang", referenceGlyphName="A", graphicType="dupe")
            strike.glyphs["wide"] = Glyph(glyphName="wide", referenceGlyphName="wide", graphicType="dupe")
        table.strikes = {16: strike}
        if kind == "sbix-dupe":
            small = Strike(ppem=8)
            small.glyphs["A"] = Glyph(glyphName="A", graphicType="png ", imageData=bitmap_png(bytes([0, 255, 0, 255] * 64)))
            large = Strike(ppem=32)
            large.glyphs["seal"] = Glyph(glyphName="seal", graphicType="png ", imageData=bitmap_png())
            table.strikes.update({8: small, 32: large})
        font["sbix"] = table
    else:
        # One small-metrics bitmap, selected by a format-1 CBLC index subtable.
        image_format = 17 if kind in ["cbdt-png", "cbdt-mismatch"] else 1
        if image_format == 17:
            png = bitmap_png()
            data = struct.pack(">I", len(png)) + png
        elif kind == "cbdt-mask":
            data = bytes([255] * 64)
        else:
            data = bytes(channel for r, g, b, a in zip(*[iter(bitmap_pixels())] * 4)
                         for channel in ((b * a + 127) // 255, (g * a + 127) // 255, (r * a + 127) // 255, a))
        glyph = struct.pack(">BBbbB", 8, 7 if kind == "cbdt-mismatch" else 8, -2, 10, 12) + data
        cbdt = struct.pack(">I", 0x30000) + glyph
        line_metrics = struct.pack(">bbBbbbbbbbbb", 12, -4, 12, 1, 0, 0, -2, 0, 10, -2, 0, 0)
        bitmap_size = (struct.pack(">IIII", 56, 24, 1, 0) + line_metrics * 2
                       + struct.pack(">HHBBBb", font.getGlyphID("A"), font.getGlyphID("A"), 16, 16, 8 if kind == "cbdt-mask" else 32, 1))
        index_array = struct.pack(">HHI", font.getGlyphID("A"), font.getGlyphID("A"), 8)
        index_table = struct.pack(">HHIII", 1, image_format, 4, 0, len(glyph))
        cblc = struct.pack(">II", 0x30000, 1) + bitmap_size + index_array + index_table
        for tag, data in [("CBDT", cbdt), ("CBLC", cblc)]:
            table = DefaultTable(tag)
            table.data = data
            font[tag] = table
    return font


def make_cff_font():
    from fontTools.pens.t2CharStringPen import T2CharStringPen

    font = make_font("Sauva CFF")
    glyph_set = font.getGlyphSet()
    charstrings = {}
    for name in font.getGlyphOrder():
        pen = T2CharStringPen(font["hmtx"].metrics[name][0], glyph_set)
        glyph_set[name].draw(pen)
        charstrings[name] = pen.getCharString()
    del font["glyf"], font["loca"]
    font.sfntVersion = "OTTO"
    builder = FontBuilder(font=font)
    builder.setupCFF("SauvaCFF", {"FullName": "Sauva CFF", "FamilyName": "Sauva CFF", "Weight": "Regular"}, charstrings, {})
    builder.setupMaxp()
    return font


if __name__ == "__main__":
    make_font().save(ROOT / "outline.ttf")
    make_cff_font().save(ROOT / "outline.otf")
    last_resort = make_font("Sauva Last Resort")
    last_resort["head"].flags |= 1 << 14
    last_resort.save(ROOT / "last-resort.ttf")
    collection = TTCollection()
    collection.fonts = [make_font("Sauva Partial", False, "Version 2.500"), make_font()]
    collection.save(ROOT / "collection.ttc")
    unpositioned = make_font("Sauva Unpositioned")
    del unpositioned["GPOS"]
    unpositioned.save(ROOT / "unpositioned.ttf")
    for version in [0, 1]:
        make_color_font(version).save(ROOT / f"colr{version}.ttf")
    for kind in ["sbix", "sbix-dupe", "cbdt-png", "cbdt-bgra", "cbdt-mask", "cbdt-mismatch"]:
        make_bitmap_font(kind).save(ROOT / f"{kind}.ttf")
