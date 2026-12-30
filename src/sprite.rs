use image::RgbaImage;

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
}
