use std::io::Cursor;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ratatui::layout::Rect;
use rstest::rstest;

use crate::{
    glyph::{
        CanvasSize, GlyphImage, GlyphPreview, GlyphRenderError, GlyphRenderer,
        font::FontCollection,
        settings::{GlyphPreviewSettings, RgbaColor},
        shape::GlyphShaper,
        visible_bounds,
    },
    image::{RgbaImage, iterm2},
    unicode::CodePoint,
};

const OUTLINE: &[u8] = include_bytes!("../../tests/fonts/outline.ttf");
const CFF: &[u8] = include_bytes!("../../tests/fonts/outline.otf");
const COLR0: &[u8] = include_bytes!("../../tests/fonts/colr0.ttf");
const COLR1: &[u8] = include_bytes!("../../tests/fonts/colr1.ttf");
const SBIX: &[u8] = include_bytes!("../../tests/fonts/sbix.ttf");
const CBDT: &[u8] = include_bytes!("../../tests/fonts/cbdt-png.ttf");
const BGRA: &[u8] = include_bytes!("../../tests/fonts/cbdt-bgra.ttf");

fn renderer(data: &[u8], settings: GlyphPreviewSettings) -> GlyphRenderer {
    GlyphRenderer {
        fonts: FontCollection::from_data(data),
        shaper: GlyphShaper::default(),
        settings,
    }
}

fn render(renderer: &mut GlyphRenderer, value: u32, size: CanvasSize) -> GlyphImage {
    match renderer
        .render(CodePoint::new(value).unwrap(), size)
        .unwrap()
    {
        GlyphPreview::Ready(image) | GlyphPreview::CombiningContext(image) => image,
        other => panic!("expected an image for U+{value:04X}, got {other:?}"),
    }
}

#[rstest]
#[case(0x41, 80, 64)]
#[case(0x42, 80, 64)]
#[case(0x57, 80, 64)]
#[case(0x57, 1024, 1024)]
#[case(0x301, 160, 120)]
#[case(0x1e4ec, 160, 120)]
#[case(0x3d000, 160, 120)]
fn fits_outlines_overhangs_wide_glyphs_and_recent_characters(
    #[case] value: u32,
    #[case] width: u16,
    #[case] height: u16,
) {
    let mut renderer = renderer(OUTLINE, GlyphPreviewSettings::default());
    let size = CanvasSize::new(width, height).unwrap();
    let image = render(&mut renderer, value, size);
    let bounds = visible_bounds(size, image.rgba()).expect("the glyph has ink");
    assert!(bounds.x >= width / 10 && bounds.y >= height / 10);
    assert!(bounds.x + bounds.width <= width - width / 10);
    assert!(bounds.y + bounds.height <= height - height / 10);
    assert!((i32::from(bounds.y) * 2 + i32::from(bounds.height) - i32::from(height)).abs() <= 1);
    assert_eq!(image.font().family(), "Sauva Outline");
    assert_eq!(image.font().version(), Some("Version 1.250"));
}

#[test]
fn outline_output_preserves_straight_alpha_and_foreground_opacity() {
    let fg = RgbaColor::rgba(213, 107, 51, 128);
    let mut renderer = renderer(
        OUTLINE,
        GlyphPreviewSettings {
            fg,
            ..GlyphPreviewSettings::default()
        },
    );
    let image = render(&mut renderer, 0x41, CanvasSize::new(80, 64).unwrap());
    let pixels = image.rgba().as_chunks::<4>().0;
    assert!(pixels.contains(&fg.channels()));
    assert!(pixels.iter().any(|p| p[3] > 0 && p[3] < 128));
    assert!(
        pixels
            .iter()
            .filter(|p| p[3] > 0)
            .all(|p| p[..3] == fg.channels()[..3] && p[3] <= 128)
    );
}

#[test]
fn collection_render_uses_the_face_that_contains_the_dotted_circle() {
    let mut renderer = renderer(
        include_bytes!("../../tests/fonts/collection.ttc"),
        GlyphPreviewSettings::default(),
    );
    let size = CanvasSize::new(160, 120).unwrap();
    let partial = render(&mut renderer, 0x41, size);
    assert_eq!(partial.font().family(), "Sauva Partial");
    assert_eq!(partial.font().version(), Some("Version 2.500"));
    let mark = render(&mut renderer, 0x301, size);
    assert_eq!(mark.font().family(), "Sauva Outline");
    assert_eq!(mark.font().version(), Some("Version 1.250"));
    assert!(visible_bounds(size, mark.rgba()).is_some());
}

#[rstest]
#[case(OUTLINE)]
#[case(COLR1)]
fn rendered_pixels_survive_the_terminal_png_output_path(#[case] data: &[u8]) {
    let mut renderer = renderer(data, GlyphPreviewSettings::default());
    let size = CanvasSize::new(80, 64).unwrap();
    let image = render(&mut renderer, 0x41, size);
    let rgba = RgbaImage::new(80, 64, image.rgba()).unwrap();
    let encoded = iterm2::encode_rgba(rgba, Rect::new(0, 0, 10, 4), 1).unwrap();
    let payload = encoded
        .rsplit_once(':')
        .unwrap()
        .1
        .trim_end_matches("\x07\x1b8");
    let png = STANDARD.decode(payload).unwrap();
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    let mut decoded = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut decoded).unwrap();
    assert_eq!((info.width, info.height), (80, 64));
    assert_eq!(&decoded[..info.buffer_size()], image.rgba());
}

#[rstest]
#[case(COLR0)]
#[case(COLR1)]
fn color_outlines_preserve_palette_alpha_and_foreground_color(#[case] data: &[u8]) {
    let fg = RgbaColor::rgba(0, 255, 0, 128);
    let mut renderer = renderer(
        data,
        GlyphPreviewSettings {
            fg,
            ..GlyphPreviewSettings::default()
        },
    );
    let image = render(&mut renderer, 0x41, CanvasSize::new(160, 120).unwrap());
    let pixels = image.rgba().as_chunks::<4>().0;
    assert!(
        pixels.contains(&fg.channels()),
        "the context color has the configured opacity"
    );
    assert!(
        pixels.contains(&[0, 0, 255, 128]),
        "palette alpha is independent of foreground opacity"
    );
    assert!(
        pixels
            .iter()
            .any(|p| p[0] > 150 && p[2] < 100 && p[3] > 128)
    );
    assert!(pixels.iter().any(|p| p[3] == 0));
}

#[test]
fn colrv1_gradient_has_interpolated_palette_colors() {
    let mut renderer = renderer(COLR1, GlyphPreviewSettings::default());
    let image = render(&mut renderer, 0x41, CanvasSize::new(160, 120).unwrap());
    let colors: std::collections::HashSet<_> = image
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 0 && p[2] > 0 && p[1] == 0 && p[3] > 0)
        .collect();
    assert!(
        colors.len() > 20,
        "the gradient must retain a range of colors"
    );
}

#[rstest]
#[case(0, 255)]
#[case(128, 127)]
fn colrv1_compositing_can_reveal_pixels_when_foreground_opacity_decreases(
    #[case] foreground_alpha: u8,
    #[case] expected_alpha: u8,
) {
    let settings = GlyphPreviewSettings {
        fg: RgbaColor::rgba(0, 255, 0, foreground_alpha),
        ..GlyphPreviewSettings::default()
    };
    let image = render(
        &mut renderer(COLR1, settings),
        0x3d000,
        CanvasSize::new(125, 125).unwrap(),
    );
    assert!(
        image
            .rgba()
            .as_chunks::<4>()
            .0
            .contains(&[255, 0, 0, expected_alpha])
    );
}

#[rstest]
#[case(COLR0)]
#[case(COLR1)]
#[case(OUTLINE)]
fn fully_transparent_context_color_still_produces_an_image(#[case] data: &[u8]) {
    let mut renderer = renderer(
        data,
        GlyphPreviewSettings {
            fg: RgbaColor::rgba(0, 0, 0, 0),
            ..GlyphPreviewSettings::default()
        },
    );
    let image = render(&mut renderer, 0x42, CanvasSize::new(160, 120).unwrap());
    assert!(image.rgba().iter().all(|&value| value == 0));
}

#[rstest]
#[case(0x41)]
#[case(0x42)]
#[case(0x57)]
#[case(0x301)]
fn cff_outlines_and_marks_render_with_padding(#[case] value: u32) {
    let size = CanvasSize::new(160, 120).unwrap();
    let image = render(
        &mut renderer(CFF, GlyphPreviewSettings::default()),
        value,
        size,
    );
    let bounds = visible_bounds(size, image.rgba()).unwrap();
    assert!(bounds.x >= 16 && bounds.y >= 12);
    assert!(bounds.x + bounds.width <= 144 && bounds.y + bounds.height <= 108);
    assert_eq!(image.font().family(), "Sauva CFF");
}

#[rstest]
#[case(0x20, GlyphPreview::Blank)]
#[case(0xad, GlyphPreview::Blank)]
#[case(0x200d, GlyphPreview::Blank)]
#[case(0x10ffff, GlyphPreview::Missing)]
#[case(0xd800, GlyphPreview::NotScalar)]
fn classifies_non_image_results(#[case] value: u32, #[case] expected: GlyphPreview) {
    let preview = renderer(OUTLINE, GlyphPreviewSettings::default())
        .render(
            CodePoint::new(value).unwrap(),
            CanvasSize::new(160, 120).unwrap(),
        )
        .unwrap();
    assert!(
        preview == expected,
        "unexpected classification for U+{value:04X}"
    );
}

#[rstest]
#[case(0x301)]
#[case(0x5b0)]
#[case(0x1e4ec)]
#[case(0x903)]
#[case(0x20dd)]
fn combining_marks_are_identified_as_contextual_previews(#[case] value: u32) {
    let preview = renderer(OUTLINE, GlyphPreviewSettings::default())
        .render(
            CodePoint::new(value).unwrap(),
            CanvasSize::new(160, 120).unwrap(),
        )
        .unwrap();
    assert!(matches!(preview, GlyphPreview::CombiningContext(_)));
}

#[rstest]
#[case(0x301)]
#[case(0x1e4ec)]
fn marks_without_font_positioning_tables_render_with_a_dotted_circle(#[case] value: u32) {
    let mut renderer = renderer(
        include_bytes!("../../tests/fonts/unpositioned.ttf"),
        GlyphPreviewSettings::default(),
    );
    let size = CanvasSize::new(160, 120).unwrap();
    let image = render(&mut renderer, value, size);
    let bounds = visible_bounds(size, image.rgba()).unwrap();
    assert!(bounds.x >= 16 && bounds.x + bounds.width <= 144);
    assert!(bounds.y >= 12 && bounds.y + bounds.height <= 108);
    assert!(
        bounds.height > 60,
        "both the dotted circle and the accent must be visible"
    );
}

#[rstest]
#[case(SBIX)]
#[case(CBDT)]
#[case(BGRA)]
fn color_bitmaps_retain_their_colors_opacity_and_orientation(#[case] data: &[u8]) {
    let mut renderer = renderer(
        data,
        GlyphPreviewSettings {
            fg: RgbaColor::rgb(0, 255, 0),
            ..GlyphPreviewSettings::default()
        },
    );
    let size = CanvasSize::new(160, 120).unwrap();
    let image = render(&mut renderer, 0x41, size);
    let bounds = visible_bounds(size, image.rgba()).unwrap();
    let pixel = |fraction: u16| {
        let x = bounds.x + bounds.width * fraction / 4;
        let y = bounds.y + bounds.height / 2;
        &image.rgba()[(usize::from(y) * usize::from(size.width()) + usize::from(x)) * 4..][..4]
    };
    assert_eq!(pixel(1), [255, 0, 0, 255]);
    assert_eq!(pixel(3), [0, 0, 255, 128]);
    assert!(bounds.x > 0 && bounds.x + bounds.width < size.width());
    assert!(bounds.y > 0 && bounds.y + bounds.height < size.height());
    assert!((i32::from(bounds.width) - i32::from(bounds.height)).abs() <= 1);
}

#[test]
fn raw_bgra_and_png_bitmaps_produce_the_same_pixels() {
    let size = CanvasSize::new(160, 120).unwrap();
    let png = render(
        &mut renderer(CBDT, GlyphPreviewSettings::default()),
        0x41,
        size,
    );
    let raw = render(
        &mut renderer(BGRA, GlyphPreviewSettings::default()),
        0x41,
        size,
    );
    assert_eq!(raw.rgba(), png.rgba());
}

#[test]
fn embedded_monochrome_strikes_do_not_replace_scalable_outlines() {
    let size = CanvasSize::new(160, 120).unwrap();
    let outline = render(
        &mut renderer(OUTLINE, GlyphPreviewSettings::default()),
        0x41,
        size,
    );
    let embedded = render(
        &mut renderer(
            include_bytes!("../../tests/fonts/cbdt-mask.ttf"),
            GlyphPreviewSettings::default(),
        ),
        0x41,
        size,
    );
    assert_eq!(embedded.rgba(), outline.rgba());
}

#[rstest]
#[case(COLR0)]
#[case(COLR1)]
#[case(SBIX)]
#[case(CBDT)]
#[case(BGRA)]
fn palette_and_bitmap_colors_composite_over_the_configured_background(#[case] data: &[u8]) {
    let settings = GlyphPreviewSettings {
        fg: RgbaColor::rgba(0, 0, 0, 0),
        bg: RgbaColor::rgb(0, 255, 0),
        ..GlyphPreviewSettings::default()
    };
    let bg = settings.bg.channels();
    let image = render(
        &mut renderer(data, settings),
        0x41,
        CanvasSize::new(160, 120).unwrap(),
    );
    let pixels = image.rgba().as_chunks::<4>().0;
    assert_eq!(pixels[0], bg);
    assert!(pixels.contains(&[0, 127, 128, 255]));
    assert!(pixels.iter().all(|p| p[3] == 255));
}

#[test]
fn corrupt_embedded_png_is_reported_as_a_rendering_error() {
    let mut data = CBDT.to_vec();
    let offset = data.windows(4).position(|bytes| bytes == b"IDAT").unwrap();
    data[offset + 4] ^= 0xff;
    let result = renderer(&data, GlyphPreviewSettings::default()).render(
        CodePoint::new(0x41).unwrap(),
        CanvasSize::new(160, 120).unwrap(),
    );
    assert!(matches!(
        result,
        Err(GlyphRenderError::FontProcessingFailed)
    ));
}

#[test]
fn rejects_png_dimensions_that_disagree_with_the_font_metrics() {
    let result = renderer(
        include_bytes!("../../tests/fonts/cbdt-mismatch.ttf"),
        GlyphPreviewSettings::default(),
    )
    .render(
        CodePoint::new(0x41).unwrap(),
        CanvasSize::new(160, 120).unwrap(),
    );
    assert!(matches!(
        result,
        Err(GlyphRenderError::FontProcessingFailed)
    ));
}

#[test]
fn rejects_oversized_native_bitmaps_before_decoding_pixels() {
    let mut data = SBIX.to_vec();
    let png_start = data
        .windows(8)
        .position(|bytes| bytes == b"\x89PNG\r\n\x1a\n")
        .unwrap();
    let mut png_header = Vec::new();
    {
        let encoder = png::Encoder::new(&mut png_header, 65_535, 65_535);
        let _writer = encoder.write_header().unwrap();
    }
    // Replace the signature and IHDR, keeping the tiny original IDAT payload.
    data[png_start..png_start + 33].copy_from_slice(&png_header[..33]);
    let result = renderer(&data, GlyphPreviewSettings::default()).render(
        CodePoint::new(0x41).unwrap(),
        CanvasSize::new(160, 120).unwrap(),
    );
    assert!(matches!(
        result,
        Err(GlyphRenderError::FontProcessingFailed)
    ));
}

#[test]
fn sbix_references_reuse_bitmap_pixels_and_cycles_do_not_render() {
    let mut renderer = renderer(
        include_bytes!("../../tests/fonts/sbix-dupe.ttf"),
        GlyphPreviewSettings::default(),
    );
    let size = CanvasSize::new(160, 120).unwrap();
    let original = render(&mut renderer, 0x41, size);
    let duplicate = render(&mut renderer, 0x42, size);
    assert!(
        duplicate.rgba() == original.rgba(),
        "original bounds {:?}, duplicate bounds {:?}",
        visible_bounds(size, original.rgba()),
        visible_bounds(size, duplicate.rgba())
    );
    let cycle = renderer
        .render(CodePoint::new(0x57).unwrap(), size)
        .unwrap();
    assert_eq!(cycle, GlyphPreview::Blank);
}

#[rstest]
#[case(10, [0, 255, 0, 255])]
#[case(40, [255, 0, 0, 255])]
fn selects_a_bitmap_strike_that_contains_the_character(
    #[case] canvas: u16,
    #[case] expected_color: [u8; 4],
) {
    let mut renderer = renderer(
        include_bytes!("../../tests/fonts/sbix-dupe.ttf"),
        GlyphPreviewSettings::default(),
    );
    let image = render(
        &mut renderer,
        0x41,
        CanvasSize::new(canvas, canvas).unwrap(),
    );
    assert!(image.rgba().as_chunks::<4>().0.contains(&expected_color));
}

#[test]
fn color_compositing_that_paints_nothing_is_blank() {
    let preview = renderer(COLR1, GlyphPreviewSettings::default())
        .render(
            CodePoint::new(0x20).unwrap(),
            CanvasSize::new(160, 120).unwrap(),
        )
        .unwrap();
    assert_eq!(preview, GlyphPreview::Blank);
}
