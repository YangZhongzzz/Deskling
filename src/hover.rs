pub const HOVER_PAD: u32 = 6;
pub const GLOW_COLOR: (u8, u8, u8) = (190, 222, 250);
pub const OUTLINE_COLOR: (u8, u8, u8) = (104, 165, 225);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlowLayer {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
}

fn premul(color: (u8, u8, u8), alpha: u8) -> u32 {
    let (r, g, b) = color;
    let a = alpha as u32;
    let pr = (r as u32 * a) / 255;
    let pg = (g as u32 * a) / 255;
    let pb = (b as u32 * a) / 255;
    (a << 24) | (pr << 16) | (pg << 8) | pb
}

pub fn build_glow_layer(base: &crate::sprite::Sprite) -> GlowLayer {
    let w = base.width + 2 * HOVER_PAD;
    let h = base.height + 2 * HOVER_PAD;
    let mut pixels = vec![0u32; (w * h) as usize];
    let mut silhouette = vec![false; (base.width * base.height) as usize];
    for (i, &p) in base.pixels.iter().enumerate() {
        silhouette[i] = (p >> 24) != 0;
    }

    let pad = HOVER_PAD as i32;
    let w_i = w as i32;
    let h_i = h as i32;
    // Draw far rings first so the closer (inner) rings overwrite them.
    for d in (1..=HOVER_PAD).rev() {
        let (color, alpha) = if d <= 2 {
            (OUTLINE_COLOR, 255u8)
        } else {
            let a = (255 * (HOVER_PAD + 1 - d) / (HOVER_PAD - 1)) as u8;
            (GLOW_COLOR, a)
        };
        let px = premul(color, alpha);
        let dd = d as i32;
        for by in 0..base.height as i32 {
            for bx in 0..base.width as i32 {
                if !silhouette[(by * base.width as i32 + bx) as usize] {
                    continue;
                }
                for dy in -dd..=dd {
                    for dx in -dd..=dd {
                        if dx.abs().max(dy.abs()) != dd {
                            continue;
                        }
                        let gx = bx + dx + pad;
                        let gy = by + dy + pad;
                        if gx < 0 || gy < 0 || gx >= w_i || gy >= h_i {
                            continue;
                        }
                        pixels[(gy * w_i + gx) as usize] = px;
                    }
                }
            }
        }
    }

    GlowLayer {
        width: w,
        height: h,
        pixels,
    }
}

pub fn scale_glow(glow: &GlowLayer, factor: u32) -> GlowLayer {
    let (w, h, px) =
        crate::sprite::scale_nearest_pixels(&glow.pixels, glow.width, glow.height, factor);
    GlowLayer {
        width: w,
        height: h,
        pixels: px,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle_base() -> crate::sprite::Sprite {
        let w = 24usize;
        let mut px = vec![0u32; w * w];
        for y in 0..w {
            for x in 0..w {
                let dx = x as i32 - 11;
                let dy = y as i32 - 11;
                if dx * dx + dy * dy <= 16 {
                    px[y * w + x] = 0xFF_FF_FF_FF;
                }
            }
        }
        crate::sprite::Sprite {
            width: w as u32,
            height: w as u32,
            pixels: px,
        }
    }

    #[test]
    fn glow_sizes_and_transparent_corners() {
        let g = build_glow_layer(&circle_base());
        assert_eq!(
            (g.width, g.height),
            (24 + 2 * HOVER_PAD, 24 + 2 * HOVER_PAD)
        );
        assert_eq!(g.pixels[0], 0);
        assert_eq!(g.pixels[(g.width - 1) as usize], 0);
        let blue_ish = g
            .pixels
            .iter()
            .filter(|&&p| p != 0 && (p & 0xFF) > ((p >> 16) & 0xFF))
            .count();
        assert!(blue_ish > 0);
    }

    #[test]
    fn scale_glow_nearest_doubles() {
        let g = build_glow_layer(&circle_base());
        let big = scale_glow(&g, 2);
        assert_eq!((big.width, big.height), (g.width * 2, g.height * 2));
        assert_eq!(big.pixels[1 * big.width as usize + 1], g.pixels[0]);
    }
}
