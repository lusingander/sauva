use std::sync::Arc;

use harfrust::font::glyph::{
    GlyphSourceOrder,
    bitmap::{BitmapGlyph, BitmapSource, Origin, Pixels},
};
use skrifa::{FontRef, MetadataProvider, string::StringId};
use vello_cpu::{
    Glyph, Image, ImageSource, Pixmap, RenderContext, Resources,
    color::{AlphaColor, PremulRgba8, Srgb},
    kurbo::{Affine, Rect},
};

use crate::glyph::{
    GlyphRenderError, MAX_CANVAS_DIMENSION, MAX_CANVAS_PIXELS, font::LoadedFont,
    settings::RgbaColor, shape::ShapedRun,
};

// Native strikes are decoded before scaling; bound that allocation separately
// from the output canvas (up to 64 MiB of RGBA pixels).
const MAX_BITMAP_PIXELS: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct RasterizedGlyph {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    pub pixels: RasterizedPixels,
}

#[derive(Debug, Clone)]
pub enum RasterizedPixels {
    Mask(Vec<u8>),
    Color(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct RasterizedRun {
    pub glyphs: Vec<RasterizedGlyph>,
    pub advance: f32,
    pub bounds: RunBounds,
}

#[derive(Debug, Clone, Copy)]
pub struct RunBounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RunBounds {
    pub fn width(self) -> u32 {
        self.right.saturating_sub(self.left) as u32
    }

    pub fn height(self) -> u32 {
        self.bottom.saturating_sub(self.top) as u32
    }
}

struct GlyphPlan<'a> {
    glyph: Glyph,
    bounds: RunBounds,
    colored: bool,
    bitmap: Option<(BitmapGlyph<'a>, Rect)>,
}

pub fn rasterize_run(
    font: &LoadedFont,
    shaped: &ShapedRun,
    pixels_per_em: f32,
    fg: RgbaColor,
) -> Result<Option<RasterizedRun>, GlyphRenderError> {
    let face = FontRef::from_index(&font.data, font.index)
        .map_err(|_| GlyphRenderError::FontProcessingFailed)?;
    let scale = pixels_per_em / shaped.units_per_em;
    let bitmaps = font
        .shaping
        .bitmap_strikes_with(GlyphSourceOrder::COLOR_BITMAPS);
    let apple_emoji = bitmaps.source() == Some(BitmapSource::Sbix)
        && face
            .localized_strings(StringId::POSTSCRIPT_NAME)
            .any(|name| name.chars().eq("AppleColorEmoji".chars()));
    let metrics = font.shaping.glyph_metrics();
    let mut plans = Vec::new();
    for positioned in &shaped.glyphs {
        let id = harfrust::GlyphId::new(positioned.id);
        let x = positioned.x * scale;
        let y = positioned.y * scale;
        let color = face.color_glyphs().get(id).is_some();
        let bitmap_glyph = (!color)
            .then(|| bitmaps.select_bitmap(id, Some(pixels_per_em)))
            .flatten()
            // Prefer scalable outlines to embedded monochrome strikes.
            .filter(|bitmap| !matches!(bitmap.pixels(), Pixels::Mask(_)));
        let mut bitmap = None;
        let bounds = if let Some(source) = bitmap_glyph {
            let rect = bitmap_rect(&source, x, y, scale, pixels_per_em, apple_emoji);
            bitmap = Some((source, rect));
            pixel_bounds(
                rect.x0 as f32,
                rect.y0 as f32,
                rect.width() as f32,
                rect.height() as f32,
            )
        } else {
            let order = if color {
                GlyphSourceOrder::COLOR
            } else {
                GlyphSourceOrder::OUTLINES
            };
            let Some(extents) = metrics.with_extents_source_order(order).extents(id) else {
                continue;
            };
            pixel_bounds(
                x + extents.x_bearing * scale,
                y - extents.y_bearing * scale,
                extents.width * scale,
                extents.height * scale,
            )
        };
        if bounds.width() == 0 || bounds.height() == 0 {
            continue;
        }
        plans.push(GlyphPlan {
            glyph: Glyph {
                id: positioned.id,
                x,
                y,
            },
            bounds,
            colored: color || bitmap.is_some(),
            bitmap,
        });
    }
    let Some(bounds) = union_bounds(plans.iter().map(|plan| plan.bounds)) else {
        return Ok(None);
    };
    let advance = shaped.advance * scale;
    // Measure before allocating: unusually wide glyphs must be fitted first.
    if bounds.width() > u32::from(MAX_CANVAS_DIMENSION)
        || bounds.height() > u32::from(MAX_CANVAS_DIMENSION)
        || u64::from(bounds.width()) * u64::from(bounds.height()) > MAX_CANVAS_PIXELS as u64
    {
        return Ok(Some(RasterizedRun {
            glyphs: Vec::new(),
            advance,
            bounds,
        }));
    }

    // Keep caches for this run and its constituent glyphs, without retaining an
    // unbounded collection of outline data as the user browses different fonts.
    let mut resources = Resources::new();
    let mut glyphs = Vec::new();
    for plan in plans {
        let [r, g, b, a] = fg.channels();
        let coverage_color = if plan.colored {
            AlphaColor::from_rgba8(r, g, b, 255)
        } else {
            AlphaColor::from_rgba8(255, 255, 255, 255)
        };
        let coverage = draw_glyph(font, &plan, pixels_per_em, coverage_color, &mut resources)?;
        let actual = if plan.colored && a != 255 && plan.bitmap.is_none() {
            Some(draw_glyph(
                font,
                &plan,
                pixels_per_em,
                AlphaColor::from_rgba8(r, g, b, a),
                &mut resources,
            )?)
        } else {
            None
        };
        let image = actual.as_ref().unwrap_or(&coverage);
        // Compositing can reveal ink when the context color becomes transparent.
        // Use opaque coverage only when the configured result has no visible ink.
        let Some(crop) = pixmap_bounds(image).or_else(|| pixmap_bounds(&coverage)) else {
            continue;
        };
        let pixels = if plan.colored {
            RasterizedPixels::Color(
                crop_pixels(image, crop)
                    .flat_map(|pixel| {
                        let alpha = u32::from(pixel.a);
                        let straight = |channel: u8| {
                            (u32::from(channel) * 255 + alpha / 2)
                                .checked_div(alpha)
                                .unwrap_or_default()
                                .min(255) as u8
                        };
                        [
                            straight(pixel.r),
                            straight(pixel.g),
                            straight(pixel.b),
                            pixel.a,
                        ]
                    })
                    .collect(),
            )
        } else {
            RasterizedPixels::Mask(crop_pixels(&coverage, crop).map(|pixel| pixel.a).collect())
        };
        glyphs.push(RasterizedGlyph {
            left: plan.bounds.left + crop.left,
            top: plan.bounds.top + crop.top,
            width: crop.width(),
            height: crop.height(),
            pixels,
        });
    }
    Ok(rasterized_bounds(&glyphs).map(|bounds| RasterizedRun {
        glyphs,
        advance,
        bounds,
    }))
}

fn pixel_bounds(left: f32, top: f32, width: f32, height: f32) -> RunBounds {
    // Allow for antialiasing and vertical grid fitting outside unhinted bounds.
    RunBounds {
        left: (left.floor() as i32).saturating_sub(2),
        top: (top.floor() as i32).saturating_sub(2),
        right: ((left + width).ceil() as i32).saturating_add(2),
        bottom: ((top + height).ceil() as i32).saturating_add(2),
    }
}

fn bitmap_rect(
    bitmap: &BitmapGlyph<'_>,
    x: f32,
    y: f32,
    scale: f32,
    ppem: f32,
    apple_emoji: bool,
) -> Rect {
    let sx = ppem / f32::from(bitmap.ppem_x());
    let sy = ppem / f32::from(bitmap.ppem_y());
    let outer_x = if apple_emoji {
        0.0
    } else {
        bitmap.x_bearing() as f32 * scale
    };
    let outer_y = if apple_emoji {
        ppem / 8.0
    } else {
        -bitmap.y_bearing() as f32 * scale
    };
    let origin_y = if bitmap.origin() == Origin::BottomLeft {
        -(bitmap.height() as f32)
    } else {
        0.0
    };
    let left = x + outer_x + bitmap.inner_x_bearing() as f32 * sx;
    let top = y + outer_y + (origin_y - bitmap.inner_y_bearing() as f32) * sy;
    Rect::new(
        f64::from(left),
        f64::from(top),
        f64::from(left + bitmap.width() as f32 * sx),
        f64::from(top + bitmap.height() as f32 * sy),
    )
}

fn decode_bitmap(bitmap: &BitmapGlyph<'_>) -> Result<Pixmap, GlyphRenderError> {
    let width =
        u16::try_from(bitmap.width()).map_err(|_| GlyphRenderError::FontProcessingFailed)?;
    let height =
        u16::try_from(bitmap.height()).map_err(|_| GlyphRenderError::FontProcessingFailed)?;
    let count = usize::from(width) * usize::from(height);
    if count == 0 || count > MAX_BITMAP_PIXELS {
        return Err(GlyphRenderError::FontProcessingFailed);
    }
    match bitmap.pixels() {
        Pixels::Png(data) => {
            let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
            let info = decoder
                .read_header_info()
                .map_err(|_| GlyphRenderError::FontProcessingFailed)?;
            if info.width != u32::from(width) || info.height != u32::from(height) {
                return Err(GlyphRenderError::FontProcessingFailed);
            }
            Pixmap::from_png(std::io::Cursor::new(data))
                .map_err(|_| GlyphRenderError::FontProcessingFailed)
        }
        Pixels::Bgra(data) => {
            let mut pixmap = Pixmap::new(width, height);
            for (pixel, &[b, g, r, a]) in pixmap
                .data_mut()
                .iter_mut()
                .zip(data.data().as_chunks::<4>().0)
            {
                *pixel = PremulRgba8 { r, g, b, a };
            }
            Ok(pixmap)
        }
        Pixels::Mask(_) => Err(GlyphRenderError::FontProcessingFailed),
    }
}

fn draw_glyph(
    font: &LoadedFont,
    plan: &GlyphPlan<'_>,
    ppem: f32,
    color: AlphaColor<Srgb>,
    resources: &mut Resources,
) -> Result<Pixmap, GlyphRenderError> {
    let width = plan.bounds.width() as u16;
    let height = plan.bounds.height() as u16;
    let mut context = RenderContext::new(width, height);
    if let Some((source, rect)) = &plan.bitmap {
        let pixmap = Arc::new(decode_bitmap(source)?);
        context.set_transform(
            Affine::translate((
                rect.x0 - f64::from(plan.bounds.left),
                rect.y0 - f64::from(plan.bounds.top),
            )) * Affine::scale_non_uniform(
                rect.width() / f64::from(pixmap.width()),
                rect.height() / f64::from(pixmap.height()),
            ),
        );
        context.set_paint(Image {
            image: ImageSource::Pixmap(Arc::clone(&pixmap)),
            sampler: Default::default(),
        });
        context.fill_rect(&Rect::new(
            0.0,
            0.0,
            f64::from(pixmap.width()),
            f64::from(pixmap.height()),
        ));
    } else {
        context.set_paint(color);
        context
            .glyph_run(resources, &font.drawing)
            .font_size(ppem)
            .hint(true)
            .fill_glyphs(
                [Glyph {
                    id: plan.glyph.id,
                    x: plan.glyph.x - plan.bounds.left as f32,
                    y: plan.glyph.y - plan.bounds.top as f32,
                }]
                .into_iter(),
            )
            .map_err(|_| GlyphRenderError::FontProcessingFailed)?;
    }
    let mut pixmap = Pixmap::new(width, height);
    context.flush();
    context.render(&mut pixmap, resources);
    Ok(pixmap)
}

fn pixmap_bounds(pixmap: &Pixmap) -> Option<RunBounds> {
    union_bounds(
        pixmap
            .data()
            .iter()
            .enumerate()
            .filter(|(_, pixel)| pixel.a != 0)
            .map(|(index, _)| {
                let x = (index % usize::from(pixmap.width())) as i32;
                let y = (index / usize::from(pixmap.width())) as i32;
                RunBounds {
                    left: x,
                    top: y,
                    right: x + 1,
                    bottom: y + 1,
                }
            }),
    )
}

fn crop_pixels(
    pixmap: &Pixmap,
    bounds: RunBounds,
) -> impl Iterator<Item = &vello_cpu::color::PremulRgba8> {
    (bounds.top..bounds.bottom).flat_map(move |y| {
        let start = y as usize * usize::from(pixmap.width()) + bounds.left as usize;
        pixmap.data()[start..start + bounds.width() as usize].iter()
    })
}

fn union_bounds(bounds: impl Iterator<Item = RunBounds>) -> Option<RunBounds> {
    bounds.reduce(|a, b| RunBounds {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    })
}

fn rasterized_bounds(glyphs: &[RasterizedGlyph]) -> Option<RunBounds> {
    glyphs.iter().fold(None, |bounds, glyph| {
        let right = glyph.left.saturating_add(glyph.width as i32);
        let bottom = glyph.top.saturating_add(glyph.height as i32);
        Some(match bounds {
            Some(current) => RunBounds {
                left: current.left.min(glyph.left),
                top: current.top.min(glyph.top),
                right: current.right.max(right),
                bottom: current.bottom.max(bottom),
            },
            None => RunBounds {
                left: glyph.left,
                top: glyph.top,
                right,
                bottom,
            },
        })
    })
}
