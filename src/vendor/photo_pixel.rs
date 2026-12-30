//! Vendored from https://github.com/smresponsibilities/diypets (MIT OR Apache-2.0).
//! Photo-to-Sprite pipeline: Kuwahara edge-preserving filter -> nearest pixel-grid downsample
//! -> adaptive Oklab K-Means quantization -> crisp 1px silhouette outline & fringe cleanup.
//! Self-contained; depends only on the `image` crate and std.

use std::collections::VecDeque;

use image::{Rgba, RgbaImage};

fn rgb_to_oklab(rgb: [u8; 3]) -> (f32, f32, f32) {
    let to_lin = |c: u8| {
        let s = c as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let r = to_lin(rgb[0]);
    let g = to_lin(rgb[1]);
    let b = to_lin(rgb[2]);

    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b).cbrt();

    (
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    )
}

fn oklab_dist_sq(a: [u8; 3], b: [u8; 3]) -> f32 {
    let (l1, a1, b1) = rgb_to_oklab(a);
    let (l2, a2, b2) = rgb_to_oklab(b);
    let dl = l1 - l2;
    let da = a1 - a2;
    let db = b1 - b2;
    dl * dl + da * da + db * db
}

fn clean_fringe_and_specks(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = img.clone();
    if w == 0 || h == 0 {
        return out;
    }

    for px in out.pixels_mut() {
        let a = px[3];
        if a < 180 {
            *px = Rgba([0, 0, 0, 0]);
        } else if a < 250 {
            let mx = px[0].max(px[1]).max(px[2]);
            let mn = px[0].min(px[1]).min(px[2]);
            let lum = (px[0] as u16 + px[1] as u16 + px[2] as u16) / 3;
            if mx.saturating_sub(mn) <= 16 && (92..=228).contains(&lum) {
                *px = Rgba([0, 0, 0, 0]);
            } else {
                px[3] = 255;
            }
        } else {
            px[3] = 255;
        }
    }

    let n = (w as usize) * (h as usize);
    let mut vis = vec![false; n];
    let mut comps: Vec<Vec<(u32, u32)>> = Vec::new();
    let mut max_len = 0usize;
    let mut queue = VecDeque::new();

    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            if vis[idx] || out.get_pixel(x, y)[3] == 0 {
                continue;
            }
            vis[idx] = true;
            queue.push_back((x, y));
            let mut comp = Vec::new();
            while let Some((cx, cy)) = queue.pop_front() {
                comp.push((cx, cy));
                let nbrs = [
                    (cx.wrapping_sub(1), cy, cx > 0),
                    (cx + 1, cy, cx + 1 < w),
                    (cx, cy.wrapping_sub(1), cy > 0),
                    (cx, cy + 1, cy + 1 < h),
                ];
                for (nx, ny, ok) in nbrs {
                    if !ok {
                        continue;
                    }
                    let nidx = (ny * w + nx) as usize;
                    if !vis[nidx] && out.get_pixel(nx, ny)[3] > 0 {
                        vis[nidx] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }
            max_len = max_len.max(comp.len());
            comps.push(comp);
        }
    }

    let min_keep = (max_len / 250).max(4);
    for comp in comps {
        if comp.len() < min_keep && comp.len() < max_len {
            for (x, y) in comp {
                out.put_pixel(x, y, Rgba([0, 0, 0, 0]));
            }
        }
    }
    out
}

fn repair_silhouette_outline(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = img.clone();
    if w < 3 || h < 3 {
        return out;
    }

    let mut ink = [20u8, 22, 28];
    let mut best_lum = 95.0f32;
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let p = img.get_pixel(x, y);
            if p[3] == 0 {
                continue;
            }
            let touches_empty = img.get_pixel(x - 1, y)[3] == 0
                || img.get_pixel(x + 1, y)[3] == 0
                || img.get_pixel(x, y - 1)[3] == 0
                || img.get_pixel(x, y + 1)[3] == 0;
            if touches_empty {
                let lum = p[0] as f32 * 0.299 + p[1] as f32 * 0.587 + p[2] as f32 * 0.114;
                if lum < best_lum {
                    best_lum = lum;
                    ink = [p[0], p[1], p[2]];
                }
            }
        }
    }

    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            if img.get_pixel(x, y)[3] > 0 {
                continue;
            }
            let nbrs = [
                img.get_pixel(x - 1, y),
                img.get_pixel(x + 1, y),
                img.get_pixel(x, y - 1),
                img.get_pixel(x, y + 1),
            ];
            let has_bright_neighbor = nbrs.iter().any(|p| {
                p[3] > 0
                    && (p[0] as f32 * 0.299 + p[1] as f32 * 0.587 + p[2] as f32 * 0.114) >= 125.0
            });
            if has_bright_neighbor {
                out.put_pixel(x, y, Rgba([ink[0], ink[1], ink[2], 255]));
            }
        }
    }
    out
}

fn kuwahara_filter(img: &RgbaImage, radius: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 || radius == 0 {
        return img.clone();
    }
    let r = radius.min(4) as i32;
    let mut out = RgbaImage::new(w, h);

    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let center = img.get_pixel(x as u32, y as u32);
            if center[3] < 128 {
                out.put_pixel(x as u32, y as u32, Rgba([0, 0, 0, 0]));
                continue;
            }
            let quadrants = [(-r, 0, -r, 0), (0, r, -r, 0), (-r, 0, 0, r), (0, r, 0, r)];
            let mut best_var = f32::INFINITY;
            let mut best_rgb = [center[0], center[1], center[2]];

            for (x0, x1, y0, y1) in quadrants {
                let mut sr = 0.0f32;
                let mut sg = 0.0f32;
                let mut sb = 0.0f32;
                let mut slum = 0.0f32;
                let mut slum2 = 0.0f32;
                let mut cnt = 0.0f32;
                for dy in y0..=y1 {
                    let ny = (y + dy).clamp(0, h as i32 - 1) as u32;
                    for dx in x0..=x1 {
                        let nx = (x + dx).clamp(0, w as i32 - 1) as u32;
                        let p = img.get_pixel(nx, ny);
                        if p[3] < 128 {
                            continue;
                        }
                        let pr = p[0] as f32;
                        let pg = p[1] as f32;
                        let pb = p[2] as f32;
                        let lum = 0.299 * pr + 0.587 * pg + 0.114 * pb;
                        sr += pr;
                        sg += pg;
                        sb += pb;
                        slum += lum;
                        slum2 += lum * lum;
                        cnt += 1.0;
                    }
                }
                if cnt > 0.0 {
                    let mean_l = slum / cnt;
                    let var = (slum2 / cnt) - mean_l * mean_l;
                    if var < best_var {
                        best_var = var;
                        best_rgb = [
                            (sr / cnt).round().clamp(0.0, 255.0) as u8,
                            (sg / cnt).round().clamp(0.0, 255.0) as u8,
                            (sb / cnt).round().clamp(0.0, 255.0) as u8,
                        ];
                    }
                }
            }
            out.put_pixel(
                x as u32,
                y as u32,
                Rgba([best_rgb[0], best_rgb[1], best_rgb[2], 255]),
            );
        }
    }
    out
}

fn extract_adaptive_oklab_palette(img: &RgbaImage, k: usize) -> Vec<[u8; 3]> {
    let mut samples: Vec<[u8; 3]> = Vec::new();
    for px in img.pixels() {
        if px[3] >= 128 {
            samples.push([px[0], px[1], px[2]]);
        }
    }
    if samples.is_empty() || k == 0 {
        return Vec::new();
    }
    let k_eff = k.min(samples.len()).min(32);
    let step = (samples.len() / k_eff).max(1);
    let mut centroids: Vec<[u8; 3]> = (0..k_eff)
        .map(|i| samples[(i * step) % samples.len()])
        .collect();

    for _ in 0..8 {
        let mut sums = vec![(0u64, 0u64, 0u64, 0u64); k_eff];
        for &rgb in &samples {
            let mut best_i = 0usize;
            let mut best_d = f32::INFINITY;
            for (ci, &c) in centroids.iter().enumerate() {
                let d = oklab_dist_sq(rgb, c);
                if d < best_d {
                    best_d = d;
                    best_i = ci;
                }
            }
            sums[best_i].0 += rgb[0] as u64;
            sums[best_i].1 += rgb[1] as u64;
            sums[best_i].2 += rgb[2] as u64;
            sums[best_i].3 += 1;
        }
        for ci in 0..k_eff {
            let (sr, sg, sb, cnt) = sums[ci];
            if let (Some(r), Some(g), Some(b)) = (
                sr.checked_div(cnt),
                sg.checked_div(cnt),
                sb.checked_div(cnt),
            ) {
                centroids[ci] = [r as u8, g as u8, b as u8];
            }
        }
    }
    centroids
}

pub fn photo_to_pixel_sprite(
    img: &RgbaImage,
    target_grid: u32,
    max_colors: usize,
) -> RgbaImage {
    let grid = target_grid.clamp(16, 128);
    let smoothed = kuwahara_filter(img, 2);
    let small = image::imageops::resize(&smoothed, grid, grid, image::imageops::FilterType::Triangle);
    let palette = extract_adaptive_oklab_palette(&small, max_colors.clamp(4, 24));
    let mut out = RgbaImage::new(grid, grid);
    for (x, y, px) in small.enumerate_pixels() {
        if px[3] < 140 || palette.is_empty() {
            out.put_pixel(x, y, Rgba([0, 0, 0, 0]));
            continue;
        }
        let mut best = palette[0];
        let mut best_d = f32::INFINITY;
        for &c in &palette {
            let d = oklab_dist_sq([px[0], px[1], px[2]], c);
            if d < best_d {
                best_d = d;
                best = c;
            }
        }
        out.put_pixel(x, y, Rgba([best[0], best[1], best[2], 255]));
    }
    let cleaned = clean_fringe_and_specks(&out);
    repair_silhouette_outline(&cleaned)
}
