//! Pure image operations: decode, resize, encode and the dominant colour.
//! Everything here is CPU work; callers run it on the blocking pool.

use std::collections::HashMap;
use std::io::Cursor;

use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader};

/// Output format of a stored thumbnail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThumbFormat {
    /// Lossless WebP (the normal case).
    WebP,
    /// PNG, when WebP cannot encode the image (for example very large ones).
    Png,
}

impl ThumbFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::WebP => "webp",
            Self::Png => "png",
        }
    }
}

/// A finished thumbnail.
#[derive(Debug, Clone)]
pub struct Thumbnail {
    pub bytes: Vec<u8>,
    pub format: ThumbFormat,
    pub width: u32,
    pub height: u32,
    /// Dominant colour, `0xAARRGGBB`.
    pub color: u32,
}

/// Decode `bytes` (PNG, JPEG or WebP), shrink to `width` pixels wide keeping
/// the aspect ratio (never enlarging), encode, and compute the dominant colour.
pub fn make_thumbnail(bytes: &[u8], width: u32) -> anyhow::Result<Thumbnail> {
    let img = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()?
        .decode()?;
    let img = resize_to_width(img, width);
    let color = dominant_color(&img);
    let (bytes, format) = encode(&img)?;
    Ok(Thumbnail {
        width: img.width(),
        height: img.height(),
        bytes,
        format,
        color,
    })
}

/// Shrink to `width` keeping the aspect ratio. Images already that narrow
/// (or a width of 0) are returned unchanged.
pub fn resize_to_width(img: DynamicImage, width: u32) -> DynamicImage {
    if width == 0 || img.width() <= width {
        return img;
    }
    let height = ((u64::from(img.height()) * u64::from(width) + u64::from(img.width()) / 2)
        / u64::from(img.width()))
    .max(1) as u32;
    img.resize_exact(width, height, FilterType::CatmullRom)
}

/// Encode as lossless WebP, or PNG when WebP refuses the image.
pub fn encode(img: &DynamicImage) -> anyhow::Result<(Vec<u8>, ThumbFormat)> {
    let img = if img.color().has_alpha() {
        DynamicImage::ImageRgba8(img.to_rgba8())
    } else {
        DynamicImage::ImageRgb8(img.to_rgb8())
    };
    let mut webp = Vec::new();
    match img.write_with_encoder(WebPEncoder::new_lossless(&mut webp)) {
        Ok(()) => Ok((webp, ThumbFormat::WebP)),
        Err(e) => {
            tracing::debug!(error = %e, "WebP encoding failed; storing PNG");
            let mut png = Vec::new();
            img.write_to(&mut Cursor::new(&mut png), ImageFormat::Png)?;
            Ok((png, ThumbFormat::Png))
        }
    }
}

/// The dominant colour as `0xAARRGGBB` (alpha always `0xFF`).
///
/// The image is reduced to at most 32×32 and its opaque pixels are counted in
/// 512 colour buckets (3 bits per channel). Each pixel weighs `1 + 2 ×
/// saturation`, so a colourful area beats a slightly larger grey or white
/// border, which makes better placeholders and tints. The result is the
/// average colour of the heaviest bucket. A fully transparent image gives
/// mid grey.
pub fn dominant_color(img: &DynamicImage) -> u32 {
    let small = if img.width() > 32 || img.height() > 32 {
        img.thumbnail(32, 32).to_rgba8()
    } else {
        img.to_rgba8()
    };
    // bucket -> (weight, r sum, g sum, b sum, pixel count)
    let mut buckets: HashMap<u16, (f64, u64, u64, u64, u64)> = HashMap::new();
    for p in small.pixels() {
        let [r, g, b, a] = p.0;
        if a < 128 {
            continue;
        }
        let key = (u16::from(r >> 5) << 6) | (u16::from(g >> 5) << 3) | u16::from(b >> 5);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let saturation = if max == 0 {
            0.0
        } else {
            f64::from(max - min) / f64::from(max)
        };
        let e = buckets.entry(key).or_insert((0.0, 0, 0, 0, 0));
        e.0 += 1.0 + 2.0 * saturation;
        e.1 += u64::from(r);
        e.2 += u64::from(g);
        e.3 += u64::from(b);
        e.4 += 1;
    }
    let best = buckets.into_iter().max_by(|(ka, a), (kb, b)| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            // Deterministic tie-break.
            .then(kb.cmp(ka))
    });
    match best {
        Some((_, (_, r, g, b, n))) if n > 0 => argb((r / n) as u8, (g / n) as u8, (b / n) as u8),
        _ => argb(0x80, 0x80, 0x80),
    }
}

/// Pack an opaque colour as `0xAARRGGBB`.
pub fn argb(r: u8, g: u8, b: u8) -> u32 {
    0xFF00_0000 | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    fn png(img: DynamicImage) -> Vec<u8> {
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn resizes_to_width_keeping_aspect_ratio() {
        let src = png(DynamicImage::ImageRgb8(RgbImage::from_pixel(
            600,
            800,
            Rgb([10, 200, 30]),
        )));
        let t = make_thumbnail(&src, 256).unwrap();
        assert_eq!((t.width, t.height), (256, 341));
        assert_eq!(t.format, ThumbFormat::WebP);
        let back = image::load_from_memory(&t.bytes).unwrap();
        assert_eq!((back.width(), back.height()), (256, 341));
    }

    #[test]
    fn never_enlarges() {
        let src = png(DynamicImage::ImageRgb8(RgbImage::from_pixel(
            100,
            50,
            Rgb([0, 0, 0]),
        )));
        let t = make_thumbnail(&src, 512).unwrap();
        assert_eq!((t.width, t.height), (100, 50));
    }

    #[test]
    fn keeps_alpha() {
        let src = png(DynamicImage::ImageRgba8(RgbaImage::from_pixel(
            64,
            64,
            Rgba([255, 0, 0, 40]),
        )));
        let t = make_thumbnail(&src, 32).unwrap();
        let back = image::load_from_memory(&t.bytes).unwrap();
        assert!(back.color().has_alpha());
        // Fully see-through images fall back to grey.
        assert_eq!(t.color, 0xFF80_8080);
    }

    #[test]
    fn rejects_non_images() {
        assert!(make_thumbnail(b"<!doctype html><html></html>", 64).is_err());
    }

    #[test]
    fn dominant_colour_prefers_the_largest_colourful_area() {
        type Case = (&'static str, [u8; 3], [u8; 3], u32, u32);
        let cases: &[Case] = &[
            // (case, main colour, other colour, main rows of 10, expected)
            ("solid red", [255, 0, 0], [255, 0, 0], 10, 0xFFFF_0000),
            ("mostly blue", [0, 0, 255], [255, 255, 0], 7, 0xFF00_00FF),
            // A colourful 40% wins against a 60% grey area (weights 0.4×3 vs 0.6×1).
            (
                "colour over grey",
                [128, 128, 128],
                [0, 160, 0],
                6,
                0xFF00_A000,
            ),
        ];
        for (name, main, other, rows, want) in cases {
            let img = RgbImage::from_fn(
                10,
                10,
                |_, y| {
                    if y < *rows { Rgb(*main) } else { Rgb(*other) }
                },
            );
            assert_eq!(
                dominant_color(&DynamicImage::ImageRgb8(img)),
                *want,
                "{name}"
            );
        }
    }
}
