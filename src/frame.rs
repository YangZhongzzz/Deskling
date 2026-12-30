use crate::anim::clamp_scales;
use crate::bubble::Bubble;
use crate::sprite::Sprite;
use crate::vendor::squash::apply_squash_nearest;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Premultiplied ARGB pixels, row-major.
    pub pixels: Vec<u32>,
}

pub fn compose_frame(
    sprite: &Sprite,
    bubble: Option<&Bubble>,
    scale_x: f32,
    scale_y: f32,
) -> Frame {
    let (sx, sy) = clamp_scales(scale_x, scale_y);
    let bubble_w = bubble.map(|b| b.width).unwrap_or(0);
    let bubble_h = bubble.map(|b| b.height).unwrap_or(0);
    let width = sprite.width.max(bubble_w);
    let height = sprite.height + bubble_h;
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

    let ox = (width - sprite.width) / 2;
    let oy = height - sprite.height;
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
    fn no_bubble_passthrough_and_with_bubble_taller() {
        let s = Sprite {
            width: 8,
            height: 8,
            pixels: vec![0xFF_0000_00; 64],
        };
        let f = compose_frame(&s, None, 1.0, 1.0);
        assert_eq!((f.width, f.height), (8, 8));
        assert_eq!(f.pixels, s.pixels);

        let b = Bubble {
            width: 6,
            height: 4,
            pixels: vec![0xFF_FFFF_FF; 24],
        };
        let f2 = compose_frame(&s, Some(&b), 1.0, 1.0);
        assert_eq!((f2.width, f2.height), (8, 12));
    }

    #[test]
    fn degenerate_scale_is_clamped_not_panic() {
        let s = Sprite {
            width: 8,
            height: 8,
            pixels: vec![0; 64],
        };
        let f = compose_frame(&s, None, 0.0, 100.0);
        assert_eq!((f.width, f.height), (8, 8));
    }
}
