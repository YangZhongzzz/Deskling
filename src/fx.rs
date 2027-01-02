use crate::anim::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleKind {
    Heart,
    Note,
    Sparkle,
    Zzz,
    Star,
    Exclaim,
    Sweat,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Particle {
    pub kind: ParticleKind,
    /// Position in base-sprite pixels relative to pet's top-center `(0, 0)`.
    /// Negative `y` is above the head.
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub age: f32,
    pub lifetime: f32,
    pub sway_amp: f32,
    pub sway_freq: f32,
    pub phase: f32,
    /// Non-zero for orbiting particles (e.g. dizzy stars circling above head).
    pub orbit_rx: f32,
    pub orbit_ry: f32,
    pub orbit_speed: f32,
    pub color_variant: u8,
}

/// Snapshot passed to the frame renderer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderParticle {
    pub kind: ParticleKind,
    pub x: f32,
    pub y: f32,
    pub alpha: f32,
    pub color_variant: u8,
}

#[derive(Debug, Clone, Default)]
pub struct ParticleSystem {
    particles: Vec<Particle>,
}

const MAX_PARTICLES: usize = 24;

impl ParticleSystem {
    pub fn new() -> Self {
        Self {
            particles: Vec::new(),
        }
    }

    #[allow(dead_code)]
    pub fn clear(&mut self) {
        self.particles.clear();
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.particles.is_empty()
    }

    fn push(&mut self, p: Particle) {
        if self.particles.len() >= MAX_PARTICLES {
            self.particles.remove(0);
        }
        self.particles.push(p);
    }

    pub fn spawn_hearts(&mut self, rng: &mut Rng, count: usize) {
        for i in 0..count {
            let spread = (rng.next_f32() - 0.5) * 44.0;
            self.push(Particle {
                kind: ParticleKind::Heart,
                x: spread,
                y: 8.0 + rng.next_f32() * 14.0 - i as f32 * 4.0,
                vx: (rng.next_f32() - 0.5) * 8.0,
                vy: -(24.0 + rng.next_f32() * 12.0),
                age: -(i as f32 * 0.12),
                lifetime: 1.15 + rng.next_f32() * 0.35,
                sway_amp: 5.0 + rng.next_f32() * 4.0,
                sway_freq: 3.6 + rng.next_f32() * 1.4,
                phase: rng.next_f32() * std::f32::consts::TAU,
                orbit_rx: 0.0,
                orbit_ry: 0.0,
                orbit_speed: 0.0,
                color_variant: (rng.next_u32() % 2) as u8,
            });
        }
    }

    pub fn spawn_notes(&mut self, rng: &mut Rng, count: usize) {
        for i in 0..count {
            let side = if (i + rng.next_u32() as usize) % 2 == 0 {
                1.0
            } else {
                -1.0
            };
            self.push(Particle {
                kind: ParticleKind::Note,
                x: side * (16.0 + rng.next_f32() * 20.0),
                y: 6.0 + rng.next_f32() * 16.0,
                vx: side * (6.0 + rng.next_f32() * 8.0),
                vy: -(22.0 + rng.next_f32() * 12.0),
                age: -(i as f32 * 0.14),
                lifetime: 1.2 + rng.next_f32() * 0.35,
                sway_amp: 4.5,
                sway_freq: 4.2,
                phase: rng.next_f32() * std::f32::consts::TAU,
                orbit_rx: 0.0,
                orbit_ry: 0.0,
                orbit_speed: 0.0,
                color_variant: (rng.next_u32() % 2) as u8,
            });
        }
    }

    pub fn spawn_sparkles(&mut self, rng: &mut Rng, count: usize) {
        for i in 0..count {
            let angle = (i as f32 / count.max(1) as f32) * std::f32::consts::TAU
                + rng.next_f32() * 0.7;
            let dist = 16.0 + rng.next_f32() * 16.0;
            self.push(Particle {
                kind: ParticleKind::Sparkle,
                x: angle.cos() * dist,
                y: 12.0 + angle.sin() * (dist * 0.45) - 6.0,
                vx: angle.cos() * 18.0,
                vy: -(16.0 + rng.next_f32() * 14.0),
                age: -(i as f32 * 0.06),
                lifetime: 0.75 + rng.next_f32() * 0.25,
                sway_amp: 2.0,
                sway_freq: 6.0,
                phase: rng.next_f32() * std::f32::consts::TAU,
                orbit_rx: 0.0,
                orbit_ry: 0.0,
                orbit_speed: 0.0,
                color_variant: (rng.next_u32() % 2) as u8,
            });
        }
    }

    pub fn spawn_zzz(&mut self, rng: &mut Rng) {
        self.push(Particle {
            kind: ParticleKind::Zzz,
            x: 18.0 + rng.next_f32() * 12.0,
            y: 4.0,
            vx: 6.0 + rng.next_f32() * 3.0,
            vy: -16.0,
            age: 0.0,
            lifetime: 1.65,
            sway_amp: 3.5,
            sway_freq: 2.4,
            phase: rng.next_f32() * std::f32::consts::TAU,
            orbit_rx: 0.0,
            orbit_ry: 0.0,
            orbit_speed: 0.0,
            color_variant: 0,
        });
    }

    pub fn spawn_dizzy_stars(&mut self, duration: f32) {
        let count = 3usize;
        for i in 0..count {
            let phase = (i as f32 / count as f32) * std::f32::consts::TAU;
            self.push(Particle {
                kind: ParticleKind::Star,
                x: 0.0,
                y: -6.0,
                vx: 0.0,
                vy: 0.0,
                age: 0.0,
                lifetime: duration,
                sway_amp: 0.0,
                sway_freq: 0.0,
                phase,
                orbit_rx: 28.0,
                orbit_ry: 7.0,
                orbit_speed: 5.0,
                color_variant: (i % 2) as u8,
            });
        }
    }

    pub fn spawn_exclaim(&mut self) {
        self.push(Particle {
            kind: ParticleKind::Exclaim,
            x: 18.0,
            y: -4.0,
            vx: 2.0,
            vy: -16.0,
            age: 0.0,
            lifetime: 0.72,
            sway_amp: 0.0,
            sway_freq: 0.0,
            phase: 0.0,
            orbit_rx: 0.0,
            orbit_ry: 0.0,
            orbit_speed: 0.0,
            color_variant: 0,
        });
    }

    pub fn spawn_sweat(&mut self) {
        self.push(Particle {
            kind: ParticleKind::Sweat,
            x: 24.0,
            y: 12.0,
            vx: 5.0,
            vy: 14.0,
            age: 0.0,
            lifetime: 0.65,
            sway_amp: 0.0,
            sway_freq: 0.0,
            phase: 0.0,
            orbit_rx: 0.0,
            orbit_ry: 0.0,
            orbit_speed: 0.0,
            color_variant: 0,
        });
    }

    pub fn update(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        for p in &mut self.particles {
            p.age += dt;
            if p.age > 0.0 && p.orbit_rx == 0.0 {
                p.x += p.vx * dt;
                p.y += p.vy * dt;
            }
        }
        self.particles.retain(|p| p.age < p.lifetime);
    }

    pub fn snapshot(&self) -> Vec<RenderParticle> {
        let mut out = Vec::with_capacity(self.particles.len());
        for p in &self.particles {
            if p.age < 0.0 {
                continue;
            }
            let t = (p.age / p.lifetime).clamp(0.0, 1.0);
            let alpha = if t < 0.16 {
                t / 0.16
            } else if t > 0.72 {
                (1.0 - t) / 0.28
            } else {
                1.0
            };
            let (x, y) = if p.orbit_rx > 0.0 {
                let angle = p.phase + p.age * p.orbit_speed;
                (p.x + angle.cos() * p.orbit_rx, p.y + angle.sin() * p.orbit_ry)
            } else {
                let sway = (p.age * p.sway_freq + p.phase).sin() * p.sway_amp;
                (p.x + sway, p.y)
            };
            out.push(RenderParticle {
                kind: p.kind,
                x,
                y,
                alpha: alpha.clamp(0.0, 1.0),
                color_variant: p.color_variant,
            });
        }
        out
    }
}

struct ParticleTemplate {
    rows: &'static [&'static str],
    outline: [u8; 3],
    fill: [u8; 3],
    highlight: [u8; 3],
}

fn template_for(kind: ParticleKind, variant: u8) -> ParticleTemplate {
    match kind {
        ParticleKind::Heart => ParticleTemplate {
            rows: &[
                ".OO...OO.",
                "OFFO.OFFO",
                "OFHFOFFFO",
                "OFFFFFFFO",
                ".OFFFFFO.",
                "..OFFFO..",
                "...OFO...",
                "....O....",
            ],
            outline: [74, 35, 56],
            fill: if variant == 0 {
                [255, 110, 156]
            } else {
                [255, 142, 178]
            },
            highlight: [255, 224, 236],
        },
        ParticleKind::Note => ParticleTemplate {
            rows: &[
                "...OOOO.",
                "...OFFFO",
                "...OF.OO",
                "...OF...",
                ".OOOF...",
                "OFFFO...",
                "OFHFO...",
                ".OOO....",
            ],
            outline: [39, 57, 84],
            fill: if variant == 0 {
                [100, 181, 255]
            } else {
                [246, 193, 79]
            },
            highlight: [255, 252, 240],
        },
        ParticleKind::Sparkle => ParticleTemplate {
            rows: &[
                "....O....",
                "...OFO...",
                "...OFO...",
                ".OOFFFOO.",
                "OFFFHFFFO",
                ".OOFFFOO.",
                "...OFO...",
                "...OFO...",
                "....O....",
            ],
            outline: [92, 65, 20],
            fill: if variant == 0 {
                [255, 208, 91]
            } else {
                [135, 206, 255]
            },
            highlight: [255, 251, 228],
        },
        ParticleKind::Zzz => ParticleTemplate {
            rows: &[
                "OOOOOOO",
                "OFFFFFO",
                "OOO.OFO",
                "...OFO.",
                "..OFO..",
                ".OFOOOO",
                "OFFFFFO",
                "OOOOOOO",
            ],
            outline: [44, 59, 99],
            fill: [166, 200, 255],
            highlight: [230, 242, 255],
        },
        ParticleKind::Star => ParticleTemplate {
            rows: &[
                "....O....",
                "...OFO...",
                "OOOFFFOOO",
                "OFFFFFFFO",
                ".OFHFFFO.",
                ".OFFFFFO.",
                "OFFFOFFFO",
                "OFO...OFO",
                ".O.....O.",
            ],
            outline: [91, 61, 14],
            fill: if variant == 0 {
                [255, 204, 71]
            } else {
                [255, 166, 94]
            },
            highlight: [255, 247, 204],
        },
        ParticleKind::Exclaim => ParticleTemplate {
            rows: &[
                ".OOO.",
                "OFFFO",
                "OFHFO",
                "OFFFO",
                ".OFO.",
                ".OOO.",
                ".OOO.",
                ".OFO.",
                ".OOO.",
            ],
            outline: [84, 32, 40],
            fill: [255, 122, 89],
            highlight: [255, 226, 186],
        },
        ParticleKind::Sweat => ParticleTemplate {
            rows: &[
                "...O...",
                "..OFO..",
                ".OFFFO.",
                "OFHFFFO",
                "OFHFFFO",
                "OFFFFFO",
                ".OFFFO.",
                "..OOO..",
            ],
            outline: [34, 64, 102],
            fill: [121, 198, 255],
            highlight: [232, 247, 255],
        },
    }
}

pub fn particle_pixel_bounds(kind: ParticleKind, scale: u32) -> (u32, u32) {
    let tpl = template_for(kind, 0);
    let cell = scale.max(1) * 2;
    let w = tpl.rows.first().map(|r| r.len()).unwrap_or(0) as u32 * cell;
    let h = tpl.rows.len() as u32 * cell;
    (w, h)
}

fn premul_pixel(a: u8, rgb: [u8; 3]) -> u32 {
    let a32 = a as u32;
    let pr = (rgb[0] as u32 * a32) / 255;
    let pg = (rgb[1] as u32 * a32) / 255;
    let pb = (rgb[2] as u32 * a32) / 255;
    (a32 << 24) | (pr << 16) | (pg << 8) | pb
}

/// Premultiplied ARGB source-over blend.
pub fn blend_over(dst: u32, src: u32) -> u32 {
    let sa = (src >> 24) & 0xFF;
    if sa == 0 {
        return dst;
    }
    if sa == 255 || dst == 0 {
        return src;
    }
    let inv = 255 - sa;
    let da = (dst >> 24) & 0xFF;
    let dr = (dst >> 16) & 0xFF;
    let dg = (dst >> 8) & 0xFF;
    let db = dst & 0xFF;

    let sr = (src >> 16) & 0xFF;
    let sg = (src >> 8) & 0xFF;
    let sb = src & 0xFF;

    let oa = (sa + (da * inv + 127) / 255).min(255);
    let or = (sr + (dr * inv + 127) / 255).min(255);
    let og = (sg + (dg * inv + 127) / 255).min(255);
    let ob = (sb + (db * inv + 127) / 255).min(255);
    (oa << 24) | (or << 16) | (og << 8) | ob
}

/// Rasterize a crisp pixel-art particle centered at `(center_x, center_y)` onto `buf`.
pub fn draw_particle(
    buf: &mut [u32],
    buf_w: u32,
    buf_h: u32,
    particle: &RenderParticle,
    center_x: i32,
    center_y: i32,
    scale: u32,
) {
    let alpha = (particle.alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    if alpha == 0 {
        return;
    }
    let tpl = template_for(particle.kind, particle.color_variant);
    let cell = (scale.max(1) * 2) as i32;
    let rows = tpl.rows.len() as i32;
    let cols = tpl.rows.first().map(|r| r.len()).unwrap_or(0) as i32;
    let origin_x = center_x - (cols * cell) / 2;
    let origin_y = center_y - (rows * cell) / 2;

    let outline_px = premul_pixel(alpha, tpl.outline);
    let fill_px = premul_pixel(alpha, tpl.fill);
    let hi_px = premul_pixel(alpha, tpl.highlight);

    for (ry, row) in tpl.rows.iter().enumerate() {
        for (rx, ch) in row.bytes().enumerate() {
            let color = match ch {
                b'O' => outline_px,
                b'F' => fill_px,
                b'H' => hi_px,
                _ => continue,
            };
            let px0 = origin_x + rx as i32 * cell;
            let py0 = origin_y + ry as i32 * cell;
            for dy in 0..cell {
                let py = py0 + dy;
                if py < 0 || py >= buf_h as i32 {
                    continue;
                }
                let row_idx = py as usize * buf_w as usize;
                for dx in 0..cell {
                    let px = px0 + dx;
                    if px >= 0 && px < buf_w as i32 {
                        let idx = row_idx + px as usize;
                        buf[idx] = blend_over(buf[idx], color);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particles_spawn_move_and_expire() {
        let mut sys = ParticleSystem::new();
        let mut rng = Rng::new(7);
        sys.spawn_hearts(&mut rng, 3);
        assert!(!sys.is_empty());

        sys.update(0.25);
        let snap1 = sys.snapshot();
        assert!(!snap1.is_empty());
        let y1 = snap1[0].y;

        sys.update(0.25);
        let snap2 = sys.snapshot();
        assert!(snap2[0].y < y1, "heart should float upward");

        for _ in 0..60 {
            sys.update(0.05);
        }
        assert!(sys.is_empty(), "particles should expire cleanly");
    }

    #[test]
    fn dizzy_stars_orbit_and_render_pixels() {
        let mut sys = ParticleSystem::new();
        sys.spawn_dizzy_stars(2.0);
        sys.update(0.2);
        let snap = sys.snapshot();
        assert_eq!(snap.len(), 3);

        let mut buf = vec![0u32; 64 * 64];
        draw_particle(&mut buf, 64, 64, &snap[0], 32, 32, 2);
        assert!(buf.iter().any(|&p| (p >> 24) > 0));
    }

    #[test]
    fn all_templates_have_uniform_row_widths() {
        let kinds = [
            ParticleKind::Heart,
            ParticleKind::Note,
            ParticleKind::Sparkle,
            ParticleKind::Zzz,
            ParticleKind::Star,
            ParticleKind::Exclaim,
            ParticleKind::Sweat,
        ];
        for kind in kinds {
            let tpl = template_for(kind, 0);
            let w = tpl.rows[0].len();
            assert!(w > 0);
            for row in tpl.rows {
                assert_eq!(row.len(), w, "mismatched row width for {kind:?}");
            }
        }
    }
}
