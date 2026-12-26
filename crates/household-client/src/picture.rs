//! The pictures a player brings along: any PNG or JPEG file, cut to the one format frames and
//! rugs have, made small and written anew. Only what comes out of here goes into a home, so a
//! file's own oddities never travel.

use household_sim::picture::{BYTES, PictureId, PictureMeta, SIDE};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader, Limits, Rgb, RgbImage};
use render_engine::material::{Sampler, TextureData};
use render_engine::wgpu;
use std::io::Cursor;

/// The format of frames and rugs: four to three.
const HIGH: u32 = SIDE * 3 / 4;
/// The largest file that is looked at, and the largest picture in it.
const FILE: usize = 40 << 20;
const PIXELS: u32 = 12_000;

fn decode(bytes: &[u8]) -> Result<DynamicImage, String> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(PIXELS);
    limits.max_image_height = Some(PIXELS);
    limits.max_alloc = Some(400 << 20);
    reader.limits(limits);
    let read = || {
        let mut decoder = reader.into_decoder()?;
        // A photograph may be stored lying on its side, with a note on how to hold it.
        let held = decoder.orientation()?;
        let mut picture = DynamicImage::from_decoder(decoder)?;
        picture.apply_orientation(held);
        Ok::<_, image::ImageError>(picture)
    };
    read().map_err(|_| "that is no PNG or JPEG picture this game can read".into())
}

/// Makes a picture of the game's own from a file's bytes.
///
/// # Errors
///
/// Why it cannot be used, in words for the player.
pub fn bring(name: &str, bytes: &[u8]) -> Result<(PictureMeta, Vec<u8>), String> {
    if bytes.len() > FILE {
        return Err("that file is too large".into());
    }
    let whole = decode(bytes)?;
    let small = whole
        .resize_to_fill(SIDE, HIGH, FilterType::Triangle)
        .to_rgba8();
    let mut flat = RgbImage::new(SIDE, HIGH);
    for (to, from) in flat.pixels_mut().zip(small.pixels()) {
        let [r, g, b, a] = from.0.map(u32::from);
        // What is see-through shows the canvas.
        let over = |c: u32| ((c * a + 246 * (255 - a)) / 255) as u8;
        *to = Rgb([over(r), over(g), over(b)]);
    }
    for quality in [88, 75, 60, 40] {
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut bytes, quality)
            .encode_image(&flat)
            .map_err(|error| error.to_string())?;
        if bytes.len() <= BYTES {
            let stem = name.rsplit(['/', '\\']).next().unwrap_or(name);
            let stem = stem.rsplit_once('.').map_or(stem, |(stem, _)| stem);
            let clean: String = stem.chars().filter(|c| !c.is_control()).take(28).collect();
            let name = if clean.trim().is_empty() {
                "A picture".into()
            } else {
                clean
            };
            let meta = PictureMeta {
                id: PictureId::of(&bytes),
                name,
                width: SIDE,
                height: HIGH,
            };
            return Ok((meta, bytes));
        }
    }
    Err("that picture stays too large".into())
}

/// A picture as a texture with its smaller levels.
pub fn texture(bytes: &[u8]) -> Result<TextureData, String> {
    Ok(levels(decode(bytes)?.to_rgba8()))
}

/// What somebody at home painted: hills under an evening sky, another for each number. The
/// better it is, the more of them and the cleaner their lines.
pub fn painted(number: u32, quality: i32) -> TextureData {
    let draw = |i: u32| hash_of(number, i) as f32 / u32::MAX as f32;
    let skies = [
        ([238, 196, 140], [196, 108, 86]),
        ([190, 212, 214], [240, 220, 180]),
        ([84, 96, 140], [226, 150, 110]),
        ([222, 208, 168], [146, 170, 160]),
    ];
    let grounds = [[92, 112, 78], [120, 84, 66], [70, 92, 104], [150, 118, 70]];
    let pick = |i: u32, of: usize| (draw(i) * of as f32) as usize % of;
    let ((top, low), ground) = (skies[pick(1, skies.len())], grounds[pick(2, grounds.len())]);
    let hills = 2 + quality.clamp(0, 99) as u32 / 25;
    let rough = (100 - quality) as f32 / 100.0;
    let (wide, high) = (160, 120);
    let sun = (0.2 + 0.6 * draw(3), 0.15 + 0.25 * draw(4));
    let whole = image::RgbaImage::from_fn(wide, high, |x, y| {
        let (u, v) = (x as f32 / wide as f32, y as f32 / high as f32);
        let blend = |a: [u8; 3], b: [u8; 3], t: f32| {
            [0, 1, 2].map(|i| f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t)
        };
        let mut colour = blend(top, low, (v * 1.6).min(1.0));
        if (u - sun.0).powi(2) * 1.78 + (v - sun.1).powi(2) < 0.006 {
            colour = [250.0, 236.0, 196.0];
        }
        for hill in 0..hills {
            let near = (hill + 1) as f32 / hills as f32;
            let at = |i: u32| draw(10 + hill * 4 + i);
            let edge = 0.35
                + 0.45 * near
                + 0.09 * (u * (3.0 + 5.0 * at(0)) + 6.3 * at(1)).sin()
                + 0.03 * (u * (11.0 + 9.0 * at(2)) + 6.3 * at(3)).sin();
            if v > edge {
                colour = blend(low, ground, 0.35 + 0.65 * near);
            }
        }
        // Strokes of the brush.
        let stroke = hash_of(number ^ (x / 5), 97 + y / 3) as f32 / u32::MAX as f32 - 0.5;
        let c = colour.map(|c| (c + stroke * (10.0 + 60.0 * rough)).clamp(0.0, 255.0) as u8);
        image::Rgba([c[0], c[1], c[2], 255])
    });
    levels(whole)
}

fn hash_of(a: u32, b: u32) -> u32 {
    let mut x = a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    x = (x ^ (x >> 12)).wrapping_mul(0x297a_2d39);
    x ^ (x >> 15)
}

fn levels(mut level: image::RgbaImage) -> TextureData {
    let (width, height) = level.dimensions();
    let mut levels = vec![level.as_raw().clone()];
    let (mut w, mut h) = (width, height);
    while w > 1 || h > 1 {
        (w, h) = ((w / 2).max(1), (h / 2).max(1));
        level = image::imageops::resize(&level, w, h, FilterType::Triangle);
        levels.push(level.as_raw().clone());
    }
    TextureData {
        width,
        height,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        levels,
        sampler: Sampler {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Sampler::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let all = image::RgbaImage::from_fn(width, height, |x, y| {
            image::Rgba([(x % 256) as u8, (y % 256) as u8, ((x * y) % 251) as u8, 200])
        });
        let mut bytes = Cursor::new(Vec::new());
        all.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn any_picture_becomes_one_of_the_games_own() {
        for (w, h) in [(900, 300), (40, 700), (3, 3)] {
            let (meta, bytes) = bring("C:\\pictures\\my cat.png", &png(w, h)).unwrap();
            assert_eq!(
                (meta.name.as_str(), meta.width, meta.height),
                ("my cat", 512, 384)
            );
            meta.check_bytes(&bytes).unwrap();
            assert_eq!(texture(&bytes).unwrap().levels.len(), 10);
        }
    }

    #[test]
    fn what_is_no_picture_is_refused() {
        assert!(bring("a.png", b"not a picture").is_err());
        let cut = png(200, 200);
        assert!(bring("a.png", &cut[..cut.len() / 2]).is_err());
    }
}
