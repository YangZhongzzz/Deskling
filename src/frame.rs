use crate::anim::clamp_scales;
use crate::bubble::Bubble;
use crate::hover::GlowLayer;
use crate::sprite::Sprite;
use crate::vendor::squash::apply_squash_nearest;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Premultiplied ARGB pixels, row-major.
    pub pixels: Vec<u32>,
}

pub fn sprite_x_offset(frame_width: u32, sprite_width: u32) -> u32 {
    frame_width.saturating_sub(sprite_width) / 2
}

pub fn sprite_y_offset(bubble_h: u32, pad: u32) -> u32 {
    bubble_h + pad
}

pub fn compose_frame(
    sprite: &Sprite,
    bubble: Option<&Bubble>,
    glow: Option<&GlowLayer>,
    pad: u32,
    scale_x: f32,
    scale_y: f32,
) -> Frame {
    let (sx, sy) = clamp_scales(scale_x, scale_y);
    let bubble_w = bubble.map(|b| b.width).unwrap_or(0);
    let bubble_h = bubble.map(|b| b.height).unwrap_or(0);
    let width = (sprite.width + 2 * pad).max(bubble_w);
    let height = sprite.height + 2 * pad + bubble_h;
    let mut pixels = vec![0u32; (width * height) as usize];

    let mut squashed = vec![0u32; (sprite.width * sprite.height) as usize];
    apply_squash_nearest(
        &sprite.pixels,
        &mut squashed,
        sprite.width,
        sprite.height,
        sx,
        sy,
    );

    if let Some(g) = glow {
        let gx = (width - g.width) / 2;
        let gy = bubble_h;
        for y in 0..g.height {
            for x in 0..g.width {
                let src = g.pixels[(y * g.width + x) as usize];
                if src != 0 {
                    pixels[((gy + y) * width + (gx + x)) as usize] = src;
                }
            }
        }
    }

    let ox = sprite_x_offset(width, sprite.width);
    let oy = sprite_y_offset(bubble_h, pad);
    for y in 0..sprite.height {
        for x in 0..sprite.width {
            let src = squashed[(y * sprite.width + x) as usize];
            pixels[((oy + y) * width + (ox + x)) as usize] = src;
        }
    }

    if let Some(b) = bubble {
        let bx = (width - b.width) / 2;
        for y in 0..b.height {
            for x in 0..b.width {
                let src = b.pixels[(y * b.width + x) as usize];
                if src != 0 {
                    pixels[(y * width + (bx + x)) as usize] = src;
                }
            }
        }
    }

    Frame {
        width,
        height,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_bubble_no_glow_no_pad_passthrough() {
        let s = Sprite {
            width: 8,
            height: 8,
            pixels: vec![0xFF_0000_00; 64],
        };
        let f = compose_frame(&s, None, None, 0, 1.0, 1.0);
        assert_eq!((f.width, f.height), (8, 8));
        assert_eq!(f.pixels, s.pixels);
    }

    #[test]
    fn pad_adds_transparent_margin() {
        let s = Sprite {
            width: 8,
            height: 8,
            pixels: vec![0xFF_11_22_33; 64],
        };
        let f = compose_frame(&s, None, None, 2, 1.0, 1.0);
        assert_eq!((f.width, f.height), (12, 12));
        assert_eq!(f.pixels[0], 0);
        assert_eq!(f.pixels[(2 * 12 + 2) as usize], 0xFF_11_22_33);
    }

    #[test]
    fn glow_composited_behind_sprite() {
        let s = Sprite {
            width: 8,
            height: 8,
            pixels: vec![0xFF_11_22_33; 64],
        };
        let mut gp = vec![0u32; 12 * 12];
        gp[0] = 0xFF_99_AA_FF;
        let g = GlowLayer {
            width: 12,
            height: 12,
            pixels: gp,
        };
        let f = compose_frame(&s, None, Some(&g), 2, 1.0, 1.0);
        assert_eq!((f.width, f.height), (12, 12));
        assert_eq!(f.pixels[0], 0xFF_99_AA_FF);
        assert_eq!(f.pixels[(2 * 12 + 2) as usize], 0xFF_11_22_33);
    }

    #[test]
    fn with_bubble_taller_no_pad() {
        let s = Sprite {
            width: 8,
            height: 8,
            pixels: vec![0xFF_0000_00; 64],
        };
        let b = Bubble {
            width: 6,
            height: 4,
            pixels: vec![0xFF_FFFF_FF; 24],
        };
        let f = compose_frame(&s, Some(&b), None, 0, 1.0, 1.0);
        assert_eq!((f.width, f.height), (8, 12));
    }

    #[test]
    fn degenerate_scale_clamped() {
        let s = Sprite {
            width: 8,
            height: 8,
            pixels: vec![0; 64],
        };
        let f = compose_frame(&s, None, None, 0, 0.0, 100.0);
        assert_eq!((f.width, f.height), (8, 8));
    }

    #[test]
    fn offsets_center_sprite_within_frame() {
        assert_eq!(sprite_x_offset(12, 8), 2);
        assert_eq!(sprite_x_offset(8, 8), 0);
        assert_eq!(sprite_y_offset(4, 2), 6);
    }
}
