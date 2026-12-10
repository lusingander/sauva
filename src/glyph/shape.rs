use harfrust::{Buffer, BufferFlags, Direction, Script, ShapeOptions, ShaperFont};

use crate::{
    glyph::GlyphRenderError,
    unicode::{BidiClass, CodePoint, UnicodeDatabase},
};

#[derive(Debug, Clone, Copy)]
pub struct PositionedGlyph {
    pub id: u32,
    pub x: f32,
    pub y: f32,
}

pub struct ShapedRun {
    pub glyphs: Vec<PositionedGlyph>,
    pub advance: f32,
    pub units_per_em: f32,
}

#[derive(Default)]
pub struct GlyphShaper {
    buffer: Buffer,
}

impl GlyphShaper {
    pub fn shape(
        &mut self,
        font: &harfrust::Font,
        code_point: CodePoint,
        dotted_circle: bool,
    ) -> Result<ShapedRun, GlyphRenderError> {
        self.buffer.clear();
        self.buffer.set_script(Some(shaping_script(code_point)));
        self.buffer.set_direction(shaping_direction(code_point));
        self.buffer
            .set_flags(BufferFlags::DO_NOT_INSERT_DOTTED_CIRCLE);
        if dotted_circle {
            self.buffer.push(0x25cc, 0);
        }
        self.buffer.push(code_point.value(), 0);
        self.buffer.guess_segment_properties();
        harfrust::shape(
            &ShaperFont::new(font),
            &mut self.buffer,
            ShapeOptions::default(),
        )
        .map_err(|_| GlyphRenderError::FontProcessingFailed)?;

        let mut x = 0.0;
        let mut y = 0.0;
        let glyphs = self
            .buffer
            .glyph_infos()
            .iter()
            .zip(self.buffer.glyph_positions())
            .map(|(info, position)| {
                let glyph = PositionedGlyph {
                    id: info.glyph_id,
                    x: x + position.x_offset as f32,
                    // Keep the layout in the rasterizer's downward Y axis.
                    y: y - position.y_offset as f32,
                };
                x += position.x_advance as f32;
                y -= position.y_advance as f32;
                glyph
            })
            .collect();
        Ok(ShapedRun {
            glyphs,
            advance: x,
            units_per_em: f32::from(font.units_per_em()),
        })
    }
}

fn shaping_script(code_point: CodePoint) -> Script {
    match harfrust::unicode::script(code_point.value()) {
        Script::COMMON | Script::INHERITED | Script::UNKNOWN => Script::LATIN,
        script => script,
    }
}

fn shaping_direction(code_point: CodePoint) -> Direction {
    match UnicodeDatabase::lookup(code_point).bidi_class() {
        BidiClass::ArabicLetter
        | BidiClass::RightToLeft
        | BidiClass::RightToLeftEmbedding
        | BidiClass::RightToLeftIsolate
        | BidiClass::RightToLeftOverride => Direction::RightToLeft,
        _ => Direction::LeftToRight,
    }
}

#[cfg(test)]
mod tests {
    use harfrust::{Direction, GlyphId, Script};
    use rstest::rstest;

    use super::{GlyphShaper, shaping_direction, shaping_script};
    use crate::unicode::CodePoint;

    fn point(value: u32) -> CodePoint {
        CodePoint::new(value).unwrap()
    }
    fn font() -> harfrust::Font {
        harfrust::Font::new(
            include_bytes!("../../tests/fonts/outline.ttf").as_slice(),
            0,
        )
        .unwrap()
    }

    #[rstest]
    #[case(0x41, Script::LATIN, Direction::LeftToRight)]
    #[case(0x301, Script::LATIN, Direction::LeftToRight)]
    #[case(0x628, Script::ARABIC, Direction::RightToLeft)]
    #[case(0x10d50, Script::GARAY, Direction::RightToLeft)]
    #[case(0x3d000, Script::SEAL, Direction::LeftToRight)]
    fn chooses_properties_for_standalone_characters(
        #[case] value: u32,
        #[case] script: Script,
        #[case] direction: Direction,
    ) {
        assert_eq!(shaping_script(point(value)), script);
        assert_eq!(shaping_direction(point(value)), direction);
    }

    #[test]
    fn applies_garay_script_substitution() {
        let font = font();
        let run = GlyphShaper::default()
            .shape(&font, point(0x10d50), false)
            .unwrap();
        assert_eq!(run.glyphs.len(), 1);
        let extents = font
            .glyph_metrics()
            .extents(GlyphId::new(run.glyphs[0].id))
            .unwrap();
        assert_eq!(
            extents.width, 500.0,
            "the Garay locl feature replaces the 100-unit default glyph"
        );
    }

    #[rstest]
    #[case(include_bytes!("../../tests/fonts/outline.ttf"), 0x301)]
    #[case(include_bytes!("../../tests/fonts/outline.ttf"), 0x5b0)]
    #[case(include_bytes!("../../tests/fonts/outline.ttf"), 0x1e4ec)]
    #[case(include_bytes!("../../tests/fonts/unpositioned.ttf"), 0x301)]
    #[case(include_bytes!("../../tests/fonts/unpositioned.ttf"), 0x5b0)]
    fn positions_marks_over_one_dotted_circle(#[case] data: &'static [u8], #[case] value: u32) {
        let font = harfrust::Font::new(data, 0).unwrap();
        let run = GlyphShaper::default()
            .shape(&font, point(value), true)
            .unwrap();
        assert_eq!(run.glyphs.len(), 2);
        assert_eq!(run.advance, 600.0);
        let bounds: Vec<_> = run
            .glyphs
            .iter()
            .map(|glyph| {
                let extents = font
                    .glyph_metrics()
                    .extents(GlyphId::new(glyph.id))
                    .unwrap();
                (
                    glyph.x + extents.x_bearing,
                    glyph.x + extents.x_bearing + extents.width,
                )
            })
            .collect();
        assert!(bounds[0].0 < bounds[1].1 && bounds[1].0 < bounds[0].1);
    }

    #[test]
    fn reuse_does_not_retain_the_previous_character_or_properties() {
        let font = font();
        let mut shaper = GlyphShaper::default();
        shaper.shape(&font, point(0x301), true).unwrap();
        shaper.shape(&font, point(0x10d50), false).unwrap();
        let reused = shaper.shape(&font, point(0x41), false).unwrap();
        let fresh = GlyphShaper::default()
            .shape(&font, point(0x41), false)
            .unwrap();
        assert_eq!(reused.advance, fresh.advance);
        assert_eq!(reused.glyphs.len(), 1);
        assert_eq!(reused.glyphs[0].id, fresh.glyphs[0].id);
        assert_eq!(reused.glyphs[0].x, fresh.glyphs[0].x);
        assert_eq!(reused.glyphs[0].y, fresh.glyphs[0].y);
    }
}
