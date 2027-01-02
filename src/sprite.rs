use std::io::Cursor;

use image::{ImageFormat, Rgba, RgbaImage};

use crate::vendor::photo_pixel::photo_to_pixel_sprite;

pub const SPRITE_GRID: u32 = 128;
pub const MAX_COLORS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprite {
    pub width: u32,
    pub height: u32,
    /// Premultiplied ARGB pixels, row-major.
    pub pixels: Vec<u32>,
}

pub fn build_sprite(png_bytes: &[u8], target_grid: u32, max_colors: usize) -> Sprite {
    let img = image::load_from_memory(png_bytes)
        .expect("failed to decode sprite PNG")
        .to_rgba8();
    let pixel = photo_to_pixel_sprite(&img, target_grid, max_colors);
    let (width, height) = pixel.dimensions();
    Sprite {
        width,
        height,
        pixels: premultiply(&pixel),
    }
}

pub fn premultiply(img: &RgbaImage) -> Vec<u32> {
    img.pixels()
        .map(|p| {
            let a = p[3] as u32;
            let r = (p[0] as u32 * a) / 255;
            let g = (p[1] as u32 * a) / 255;
            let b = (p[2] as u32 * a) / 255;
            (a << 24) | (r << 16) | (g << 8) | b
        })
        .collect()
}

pub fn scale_nearest(s: &Sprite, factor: u32) -> Sprite {
    let (width, height, pixels) = scale_nearest_pixels(&s.pixels, s.width, s.height, factor);
    Sprite {
        width,
        height,
        pixels,
    }
}

pub fn scale_nearest_pixels(
    pixels: &[u32],
    width: u32,
    height: u32,
    factor: u32,
) -> (u32, u32, Vec<u32>) {
    let f = factor.max(1);
    let out_w = width * f;
    let out_h = height * f;
    let mut out = vec![0u32; (out_w * out_h) as usize];
    for y in 0..out_h {
        let sy = y / f;
        for x in 0..out_w {
            let sx = x / f;
            out[(y * out_w + x) as usize] = pixels[(sy * width + sx) as usize];
        }
    }
    (out_w, out_h, out)
}

#[allow(dead_code)]
pub fn encode_png_data_url(sprite: &Sprite) -> String {
    let mut img = RgbaImage::new(sprite.width, sprite.height);
    for (i, &px) in sprite.pixels.iter().enumerate() {
        let a = ((px >> 24) & 0xFF) as u8;
        let pr = ((px >> 16) & 0xFF) as u32;
        let pg = ((px >> 8) & 0xFF) as u32;
        let pb = (px & 0xFF) as u32;
        let (r, g, b) = if a == 0 {
            (0, 0, 0)
        } else {
            let a32 = a as u32;
            (
                ((pr * 255 + a32 / 2) / a32).min(255) as u8,
                ((pg * 255 + a32 / 2) / a32).min(255) as u8,
                ((pb * 255 + a32 / 2) / a32).min(255) as u8,
            )
        };
        let x = (i as u32) % sprite.width;
        let y = (i as u32) / sprite.width;
        img.put_pixel(x, y, Rgba([r, g, b, a]));
    }
    let mut png_bytes = Vec::new();
    let _ = image::DynamicImage::ImageRgba8(img).write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png);
    format!("data:image/png;base64,{}", encode_base64(&png_bytes))
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_png(size: u32) -> Vec<u8> {
        use std::io::Cursor;

        use image::{Rgba, RgbaImage};
        let mut img = RgbaImage::new(size, size);
        let c = size as f32 / 2.0;
        let r = size as f32 / 3.0;
        for (x, y, px) in img.enumerate_pixels_mut() {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            *px = if dx * dx + dy * dy <= r * r {
                Rgba([220, 40, 40, 255])
            } else {
                Rgba([0, 0, 0, 0])
            };
        }
        let mut buf = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut buf), image::ImageFormat::Png)
            .unwrap();
        buf
    }

    #[test]
    fn build_sprite_square_and_premultiplied() {
        let s = build_sprite(&synthetic_png(64), 32, 16);
        assert_eq!((s.width, s.height), (32, 32));
        assert_eq!(s.pixels.len(), 32 * 32);
        assert!(s.pixels.iter().any(|&p| (p >> 24) > 0), "some opaque");
        assert!(s.pixels.iter().any(|&p| p == 0), "some transparent");
    }

    #[test]
    fn scale_nearest_doubles_grid() {
        let s = build_sprite(&synthetic_png(64), 16, 8);
        let big = scale_nearest(&s, 2);
        assert_eq!((big.width, big.height), (32, 32));
        assert_eq!(big.pixels[1 * 32 + 1], s.pixels[0]);
    }

    #[test]
    fn scale_nearest_pixels_matches_scale_nearest() {
        let s = build_sprite(&synthetic_png(64), 16, 8);
        let a = scale_nearest(&s, 2);
        let (w, h, px) = scale_nearest_pixels(&s.pixels, s.width, s.height, 2);
        assert_eq!((a.width, a.height, a.pixels), (w, h, px));
    }

    #[test]
    fn encode_png_data_url_roundtrips_valid_png() {
        let s = build_sprite(&synthetic_png(64), 16, 8);
        let url = encode_png_data_url(&s);
        assert!(url.starts_with("data:image/png;base64,"));
        assert!(url.len() > 64);
        assert_eq!(encode_base64(b"Man"), "TWFu");
        assert_eq!(encode_base64(b"Ma"), "TWE=");
        assert_eq!(encode_base64(b"M"), "TQ==");
    }
}
