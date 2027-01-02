use crate::action::SpriteTransform;
use crate::anim::clamp_scales;
use crate::bubble::Bubble;
use crate::fx::{blend_over, draw_particle, particle_pixel_bounds, RenderParticle};
use crate::sprite::Sprite;
use crate::vendor::squash::apply_squash_nearest;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Top-left offset of the nominal unpadded sprite box inside `Frame`.
    /// Screen position is `(pet.pos.0 - anchor_x, pet.pos.1 - anchor_y)`.
    pub anchor_x: u32,
    pub anchor_y: u32,
    /// Premultiplied ARGB pixels, row-major.
    pub pixels: Vec<u32>,
}

#[allow(dead_code)]
pub fn compose_frame(
    sprite: &Sprite,
    bubble: Option<&Bubble>,
    scale_x: f32,
    scale_y: f32,
) -> Frame {
    let (sx, sy) = clamp_scales(scale_x, scale_y);
    compose_frame_ex(
        sprite,
        bubble,
        SpriteTransform {
            scale_x: sx,
            scale_y: sy,
            ..SpriteTransform::IDENTITY
        },
        &[],
        1,
    )
}

pub fn compose_frame_ex(
    sprite: &Sprite,
    bubble: Option<&Bubble>,
    transform: SpriteTransform,
    particles: &[RenderParticle],
    pet_scale: u32,
) -> Frame {
    let sw = sprite.width;
    let sh = sprite.height;
    let s_factor = pet_scale.max(1) as f32;

    // Fast path for quiet idle frames (no extra padding, identical output to legacy compose_frame).
    if transform.is_simple_squash() && particles.is_empty() {
        let (sx, sy) = clamp_scales(transform.scale_x, transform.scale_y);
        let bubble_w = bubble.map(|b| b.width).unwrap_or(0);
        let bubble_h = bubble.map(|b| b.height).unwrap_or(0);
        let width = sw.max(bubble_w);
        let height = sh + bubble_h;
        let mut pixels = vec![0u32; (width * height) as usize];

        let mut squashed = vec![0u32; (sw * sh) as usize];
        apply_squash_nearest(&sprite.pixels, &mut squashed, sw, sh, sx, sy);

        let anchor_x = (width - sw) / 2;
        let anchor_y = height - sh;
        for y in 0..sh {
            let dst_row = ((anchor_y + y) * width + anchor_x) as usize;
            let src_row = (y * sw) as usize;
            pixels[dst_row..dst_row + sw as usize]
                .copy_from_slice(&squashed[src_row..src_row + sw as usize]);
        }

        if let Some(b) = bubble {
            let bx = (width - b.width) / 2;
            blit_bubble(&mut pixels, width, height, b, bx as i32, 0);
        }

        return Frame {
            width,
            height,
            anchor_x,
            anchor_y,
            pixels,
        };
    }

    let sx = transform.scale_x.clamp(0.65, 1.30);
    let sy = transform.scale_y.clamp(0.65, 1.30);
    let off_x = transform.offset_x * s_factor;
    let off_y = transform.offset_y * s_factor;
    let rot = transform.rotation_rad;
    let (sin_r, cos_r) = rot.sin_cos();

    let cx = (sw.saturating_sub(1)) as f32 * 0.5;
    let pivot_y = if transform.center_pivot {
        (sh.saturating_sub(1)) as f32 * 0.5
    } else {
        (sh.saturating_sub(1)) as f32
    };

    // Compute tight bounding box around the transformed sprite in nominal sprite coordinates.
    let mut min_x = 0.0f32;
    let mut max_x = sw as f32;
    let mut min_y = 0.0f32;
    let mut max_y = sh as f32;

    let corners = [
        (0.0f32, 0.0f32),
        (sw as f32, 0.0f32),
        (0.0f32, sh as f32),
        (sw as f32, sh as f32),
    ];
    let mut sprite_min_x = f32::INFINITY;
    let mut sprite_max_x = f32::NEG_INFINITY;
    let mut sprite_min_y = f32::INFINITY;
    let mut sprite_max_y = f32::NEG_INFINITY;
    for (kx, ky) in corners {
        let lx = (kx - cx) * sx;
        let ly = (ky - pivot_y) * sy;
        let rx = lx * cos_r - ly * sin_r + cx + off_x;
        let ry = lx * sin_r + ly * cos_r + pivot_y + off_y;
        sprite_min_x = sprite_min_x.min(rx);
        sprite_max_x = sprite_max_x.max(rx);
        sprite_min_y = sprite_min_y.min(ry);
        sprite_max_y = sprite_max_y.max(ry);
    }
    min_x = min_x.min(sprite_min_x - 2.0);
    max_x = max_x.max(sprite_max_x + 2.0);
    min_y = min_y.min(sprite_min_y - 2.0);
    max_y = max_y.max(sprite_max_y + 2.0);

    // Expand bounds for visible particles.
    for p in particles {
        if p.alpha <= 0.005 {
            continue;
        }
        let (pw, ph) = particle_pixel_bounds(p.kind, pet_scale);
        let px = sw as f32 * 0.5 + p.x * s_factor;
        let py = p.y * s_factor;
        min_x = min_x.min(px - pw as f32 * 0.5 - 1.0);
        max_x = max_x.max(px + pw as f32 * 0.5 + 1.0);
        min_y = min_y.min(py - ph as f32 * 0.5 - 1.0);
        max_y = max_y.max(py + ph as f32 * 0.5 + 1.0);
    }

    // Expand bounds for optional speech bubble centered horizontally over nominal sprite.
    let bubble_y_rel = if let Some(b) = bubble {
        let half_bw = b.width as f32 * 0.5;
        let sprite_mid = sw as f32 * 0.5;
        min_x = min_x.min(sprite_mid - half_bw);
        max_x = max_x.max(sprite_mid + half_bw);
        let top = (-(b.height as f32)).min(sprite_min_y - b.height as f32 - 2.0);
        min_y = min_y.min(top);
        top
    } else {
        0.0
    };

    let pad_left = (-min_x).ceil().max(0.0) as u32;
    let pad_top = (-min_y).ceil().max(0.0) as u32;
    let width = (max_x.ceil() as i32 + pad_left as i32).max(sw as i32) as u32;
    let height = (max_y.ceil() as i32 + pad_top as i32).max(sh as i32) as u32;

    let anchor_x = pad_left;
    let anchor_y = pad_top;
    let mut pixels = vec![0u32; (width * height) as usize];

    // Render transformed sprite using nearest-neighbor inverse mapping.
    let inv_sx = 1.0 / sx;
    let inv_sy = 1.0 / sy;
    let draw_x0 = ((sprite_min_x.floor() as i32) + anchor_x as i32 - 1).clamp(0, width as i32);
    let draw_x1 = ((sprite_max_x.ceil() as i32) + anchor_x as i32 + 1).clamp(0, width as i32);
    let draw_y0 = ((sprite_min_y.floor() as i32) + anchor_y as i32 - 1).clamp(0, height as i32);
    let draw_y1 = ((sprite_max_y.ceil() as i32) + anchor_y as i32 + 1).clamp(0, height as i32);

    let sw_i = sw as i32;
    let sh_i = sh as i32;
    let sw_last = (sw.saturating_sub(1)) as f32;

    for dy in draw_y0..draw_y1 {
        let ry = (dy as f32 - anchor_y as f32) - off_y - pivot_y;
        let dst_row = dy as usize * width as usize;
        for dx in draw_x0..draw_x1 {
            let rx = (dx as f32 - anchor_x as f32) - off_x - cx;
            let lx = rx * cos_r + ry * sin_r;
            let ly = -rx * sin_r + ry * cos_r;
            let fx = cx + lx * inv_sx;
            let sy_f = pivot_y + ly * inv_sy;
            let sx_f = if transform.flip_x { sw_last - fx } else { fx };
            let src_x = sx_f.round() as i32;
            let src_y = sy_f.round() as i32;
            if src_x >= 0 && src_x < sw_i && src_y >= 0 && src_y < sh_i {
                let px = sprite.pixels[(src_y as u32 * sw + src_x as u32) as usize];
                if px != 0 {
                    pixels[dst_row + dx as usize] = px;
                }
            }
        }
    }

    // Draw pixel-art particles on top of the sprite.
    for p in particles {
        let px = (anchor_x as f32 + sw as f32 * 0.5 + p.x * s_factor).round() as i32;
        let py = (anchor_y as f32 + p.y * s_factor).round() as i32;
        draw_particle(&mut pixels, width, height, p, px, py, pet_scale);
    }

    // Draw speech bubble last so text is always legible.
    if let Some(b) = bubble {
        let bx = (anchor_x as i32 + (sw as i32 - b.width as i32) / 2).clamp(0, width as i32);
        let by = (anchor_y as f32 + bubble_y_rel).round() as i32;
        blit_bubble(&mut pixels, width, height, b, bx, by);
    }

    Frame {
        width,
        height,
        anchor_x,
        anchor_y,
        pixels,
    }
}

fn blit_bubble(dst: &mut [u32], dst_w: u32, dst_h: u32, bubble: &Bubble, bx: i32, by: i32) {
    for y in 0..bubble.height {
        let py = by + y as i32;
        if py < 0 || py >= dst_h as i32 {
            continue;
        }
        let dst_row = py as usize * dst_w as usize;
        let src_row = (y * bubble.width) as usize;
        for x in 0..bubble.width {
            let src = bubble.pixels[src_row + x as usize];
            if src == 0 {
                continue;
            }
            let px = bx + x as i32;
            if px >= 0 && px < dst_w as i32 {
                let idx = dst_row + px as usize;
                dst[idx] = blend_over(dst[idx], src);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::ParticleKind;

    #[test]
    fn no_bubble_passthrough_and_with_bubble_taller() {
        let s = Sprite {
            width: 8,
            height: 8,
            pixels: vec![0xFF_0000_00; 64],
        };
        let f = compose_frame(&s, None, 1.0, 1.0);
        assert_eq!((f.width, f.height), (8, 8));
        assert_eq!((f.anchor_x, f.anchor_y), (0, 0));
        assert_eq!(f.pixels, s.pixels);

        let b = Bubble {
            width: 6,
            height: 4,
            pixels: vec![0xFF_FFFF_FF; 24],
        };
        let f2 = compose_frame(&s, Some(&b), 1.0, 1.0);
        assert_eq!((f2.width, f2.height), (8, 12));
        assert_eq!((f2.anchor_x, f2.anchor_y), (0, 4));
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

    #[test]
    fn jump_and_particles_expand_frame_and_preserve_anchor() {
        let s = Sprite {
            width: 16,
            height: 16,
            pixels: vec![0xFF_1122_33; 256],
        };
        let tr = SpriteTransform {
            scale_x: 0.92,
            scale_y: 1.12,
            offset_x: 0.0,
            offset_y: -18.0,
            rotation_rad: 0.25,
            flip_x: false,
            center_pivot: false,
        };
        let p = RenderParticle {
            kind: ParticleKind::Heart,
            x: 0.0,
            y: -12.0,
            alpha: 1.0,
            color_variant: 0,
        };
        let f = compose_frame_ex(&s, None, tr, &[p], 2);
        assert!(f.width > s.width);
        assert!(f.height > s.height);
        assert!(f.anchor_y > 0, "upward jump should add top anchor padding");
        assert!(f.pixels.iter().any(|&px| px == 0xFF_1122_33));
    }

    #[test]
    fn horizontal_flip_mirrors_pixels() {
        let mut pixels = vec![0u32; 16];
        pixels[0] = 0xFF_AA00_00; // top-left pixel
        let s = Sprite {
            width: 4,
            height: 4,
            pixels,
        };
        let tr = SpriteTransform {
            flip_x: true,
            ..SpriteTransform::IDENTITY
        };
        let f = compose_frame_ex(&s, None, tr, &[], 1);
        let ax = f.anchor_x as usize;
        let ay = f.anchor_y as usize;
        assert_eq!(f.pixels[ay * f.width as usize + ax + 3], 0xFF_AA00_00);
    }
}
