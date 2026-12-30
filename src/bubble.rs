use fontdue::{Font, FontSettings, LineMetrics};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bubble {
    pub width: u32,
    pub height: u32,
    /// Premultiplied ARGB pixels, row-major.
    pub pixels: Vec<u32>,
}

pub fn load_font() -> Font {
    let bytes = include_bytes!("../assets/fonts/cjk.ttf");
    Font::from_bytes(bytes.as_slice(), FontSettings::default())
        .expect("failed to parse bundled CJK font")
}

fn premul(a: u8, r: u8, g: u8, b: u8) -> u32 {
    let pr = (r as u32 * a as u32) / 255;
    let pg = (g as u32 * a as u32) / 255;
    let pb = (b as u32 * a as u32) / 255;
    ((a as u32) << 24) | (pr << 16) | (pg << 8) | pb
}

fn line_width(font: &Font, text: &str, px: f32) -> f32 {
    text.chars()
        .map(|c| font.rasterize(c, px).0.advance_width)
        .sum()
}

pub fn render_bubble(text: &str, font: &Font, scale: u32) -> Bubble {
    let s = scale.clamp(1, 4).max(1);
    let font_px = 12.0 * s as f32;
    let text = if text.trim().is_empty() {
        "……"
    } else {
        text.trim()
    };

    let max_text_w = 320.0f32;
    let max_lines = 3usize;
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0.0f32;
    for ch in text.chars() {
        let adv = font.rasterize(ch, font_px).0.advance_width;
        if !cur.is_empty() && cur_w + adv > max_text_w {
            lines.push(std::mem::take(&mut cur));
            cur_w = 0.0;
            if lines.len() == max_lines {
                break;
            }
        }
        cur.push(ch);
        cur_w += adv;
    }
    if !cur.is_empty() && lines.len() < max_lines {
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push("……".to_string());
    }

    let lm = font.horizontal_line_metrics(font_px).unwrap_or(LineMetrics {
        ascent: font_px,
        descent: 0.0,
        line_gap: 0.0,
        new_line_size: font_px * 1.2,
    });
    let line_h = lm.new_line_size.ceil() as u32;
    let line_gap = 2 * s;
    let pad_x = 10 * s;
    let pad_y = 8 * s;
    let tail_h = 8 * s;

    let mut vis_top = f32::INFINITY;
    let mut vis_bottom = f32::NEG_INFINITY;
    for line in &lines {
        for ch in line.chars() {
            let (m, _) = font.rasterize(ch, font_px);
            vis_top = vis_top.min(m.ymin as f32);
            vis_bottom = vis_bottom.max(m.ymin as f32 + m.height as f32);
        }
    }
    if !vis_top.is_finite() {
        vis_top = 0.0;
        vis_bottom = font_px;
    }

    let longest = lines
        .iter()
        .map(|l| line_width(font, l, font_px))
        .fold(0.0f32, f32::max);
    let box_w = (longest.ceil() as u32 + pad_x * 2).clamp(32 * s, 360);
    let text_h = lines.len() as u32 * line_h + (lines.len() as u32).saturating_sub(1) * line_gap;
    let box_h = text_h + pad_y * 2;
    let block_h = (lines.len() as f32 - 1.0) * line_h as f32 + (vis_bottom - vis_top);
    let top = ((box_h as f32 - block_h) / 2.0) - lm.ascent - vis_top;
    let total_w = box_w;
    let total_h = box_h + tail_h;

    let mut buf = vec![0u32; (total_w * total_h) as usize];
    let bg = premul(244, 22, 26, 36);
    let border = premul(255, 232, 126, 62);
    let text_rgb = [250u8, 246, 238];
    let r = 8i32;

    let inside_rounded = |x: i32, y: i32, bw: i32, bh: i32, rad: i32| -> bool {
        if x < 0 || y < 0 || x >= bw || y >= bh {
            return false;
        }
        let cx = if x < rad {
            rad
        } else if x >= bw - rad {
            bw - rad - 1
        } else {
            x
        };
        let cy = if y < rad {
            rad
        } else if y >= bh - rad {
            bh - rad - 1
        } else {
            y
        };
        let dx = x - cx;
        let dy = y - cy;
        dx * dx + dy * dy <= rad * rad
    };

    for y in 0..box_h {
        for x in 0..box_w {
            if inside_rounded(x as i32, y as i32, box_w as i32, box_h as i32, r) {
                let inner = inside_rounded(
                    x as i32 - 2,
                    y as i32 - 2,
                    box_w as i32 - 4,
                    box_h as i32 - 4,
                    (r - 2).max(1),
                );
                buf[(y * total_w + x) as usize] = if inner { bg } else { border };
            }
        }
    }

    let mid = (box_w / 2) as i32;
    for dy in 0..tail_h as i32 {
        let half = (tail_h as i32 - 1 - dy).max(0);
        let y = (box_h as i32 - 2 + dy).clamp(0, total_h as i32 - 1) as usize;
        for dx in -half..=half {
            let x = (mid + dx).clamp(0, total_w as i32 - 1) as usize;
            let is_edge = dx.abs() >= half - 1 || dy == tail_h as i32 - 1;
            buf[y * total_w as usize + x] = if is_edge { border } else { bg };
        }
    }

    for (li, line) in lines.iter().enumerate() {
        let lw = line_width(font, line, font_px);
        let mut pen_x = (box_w as f32 - lw) / 2.0;
        let baseline_y = top + lm.ascent + li as f32 * (line_h + line_gap) as f32;
        for ch in line.chars() {
            let (m, bitmap) = font.rasterize(ch, font_px);
            let gx = pen_x + m.xmin as f32;
            let gy = baseline_y + m.ymin as f32;
            for (idx, &cov) in bitmap.iter().enumerate() {
                if cov == 0 {
                    continue;
                }
                let bx = (idx % m.width) as i32;
                let by = (idx / m.width) as i32;
                let px = gx.round() as i32 + bx;
                let py = gy.round() as i32 + by;
                if px >= 0 && py >= 0 && (px as u32) < total_w && (py as u32) < box_h {
                    buf[(py as u32 * total_w + px as u32) as usize] =
                        premul(cov, text_rgb[0], text_rgb[1], text_rgb[2]);
                }
            }
            pen_x += m.advance_width;
        }
    }

    Bubble {
        width: total_w,
        height: total_h,
        pixels: buf,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_cjk_and_clamps_long_text() {
        let font = load_font();
        let b = render_bubble("我在呢", &font, 2);
        assert!(b.width > 0 && b.height > 0);
        assert_eq!(b.pixels.len(), (b.width * b.height) as usize);
        assert!(b.pixels.iter().any(|&p| (p >> 24) > 0));

        let long = render_bubble(&"我".repeat(40), &font, 2);
        assert!(
            long.width <= 360 && long.height <= 168,
            "long bubble {}x{}",
            long.width,
            long.height
        );
    }

    #[test]
    fn empty_text_still_renders() {
        let b = render_bubble("", &load_font(), 2);
        assert!(b.width > 0 && b.height > 0);
    }

    #[test]
    fn text_is_vertically_centered_in_bubble() {
        let font = load_font();
        let scale = 2u32;
        let b = render_bubble("我", &font, scale);
        let text_px = 0xFF_FA_F6_EEu32;
        let mut min_y = u32::MAX;
        let mut max_y = 0u32;
        for y in 0..b.height {
            for x in 0..b.width {
                if b.pixels[(y * b.width + x) as usize] == text_px {
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        assert!(min_y < max_y, "no solid text pixels found");
        let tail_h = 8 * scale;
        let box_h = b.height - tail_h;
        let top_margin = min_y;
        let bottom_margin = box_h - 1 - max_y;
        assert!(top_margin > 2, "text too close to top: {top_margin}");
        assert!(bottom_margin > 2, "text too close to bottom: {bottom_margin}");
        let drift = top_margin as i32 - bottom_margin as i32;
        assert!(
            drift.abs() <= 3,
            "text not centered: top {top_margin}, bottom {bottom_margin}"
        );
    }
}
