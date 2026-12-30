use crate::anim::Rng;
use crate::config::{Config, Corner};
use crate::geom::Rect;
use crate::vendor::squash::SquashSpring;

pub const CLICK_DRAG_THRESHOLD_PX: f32 = 6.0;
pub const BUBBLE_SECS: f32 = 4.0;

const DEFAULT_LINES: [&str; 4] = ["我在呢", "♪", "怎么了？", "歇一歇吧"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Dragging,
    Clicked,
}

#[derive(Debug, Clone)]
pub struct Pet {
    pub state: State,
    pub pos: (i32, i32),
    pub size: (u32, u32),
    pub bubble_line: Option<String>,
    pub anim_strength: f32,
    bubble_elapsed: f32,
    pub spring: SquashSpring,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PetFrameParams {
    pub scales: (f32, f32),
    pub bubble: Option<String>,
}

pub fn is_click(distance_px: f32) -> bool {
    distance_px <= CLICK_DRAG_THRESHOLD_PX
}

pub fn corner_anchor(corner: Corner, work: Rect, size: (u32, u32)) -> (i32, i32) {
    let w = size.0 as i32;
    let h = size.1 as i32;
    match corner {
        Corner::TopLeft => (work.x, work.y),
        Corner::TopRight => (work.right() - w, work.y),
        Corner::BottomLeft => (work.x, work.bottom() - h),
        Corner::BottomRight => (work.right() - w, work.bottom() - h),
    }
}

pub fn snap_target(pos: (i32, i32), work: Rect) -> (i32, i32) {
    work.nearest_corner(pos.0, pos.1)
}

pub fn release_pos(
    pos: (i32, i32),
    size: (u32, u32),
    work: Rect,
    snap: bool,
    fixed: bool,
) -> (i32, i32) {
    if fixed || !snap {
        pos
    } else {
        let target = snap_target(pos, work);
        let corner = corner_from_point(target, work);
        corner_anchor(corner, work, size)
    }
}

pub fn resolve_start_pos(cfg: &Config, works: &[Rect], size: (u32, u32)) -> (i32, i32) {
    if works.is_empty() {
        return cfg.pos.unwrap_or((0, 0));
    }
    if let Some(p) = cfg.pos {
        if crate::geom::point_in_rects(p, works) {
            return p;
        }
    }
    corner_anchor(cfg.corner, works[0], size)
}

fn corner_from_point(p: (i32, i32), work: Rect) -> Corner {
    [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomLeft,
        Corner::BottomRight,
    ]
    .into_iter()
    .find(|&c| work.corner(c) == p)
    .unwrap_or(Corner::TopLeft)
}

pub fn new_pet(corner: Corner, work: Rect, size: (u32, u32)) -> Pet {
    Pet {
        state: State::Idle,
        pos: corner_anchor(corner, work, size),
        size,
        bubble_line: None,
        anim_strength: 1.0,
        bubble_elapsed: 0.0,
        spring: SquashSpring::default(),
    }
}

impl Pet {
    pub fn on_hover_enter(&mut self) {
        self.spring.trigger_hop();
    }

    pub fn on_click(&mut self, rng: &mut Rng, lines: &[String]) {
        let line = if lines.is_empty() {
            DEFAULT_LINES[(rng.next_u32() as usize) % DEFAULT_LINES.len()].to_string()
        } else {
            lines[(rng.next_u32() as usize) % lines.len()].clone()
        };
        self.bubble_line = Some(line);
        self.bubble_elapsed = 0.0;
        self.state = State::Clicked;
        self.spring.trigger_land();
    }

    pub fn on_drag_to(&mut self, pos: (i32, i32)) {
        self.pos = pos;
        self.state = State::Dragging;
        self.bubble_line = None;
        self.bubble_elapsed = 0.0;
    }

    #[allow(dead_code)]
    pub fn on_release(&mut self, work: Rect, snap: bool) {
        if snap {
            let target = snap_target(self.pos, work);
            let corner = corner_from_point(target, work);
            self.pos = corner_anchor(corner, work, self.size);
        }
        self.state = State::Idle;
    }

    pub fn update(&mut self, dt: f32, time: f32) -> PetFrameParams {
        let (spring_x, spring_y) = self.spring.step(dt, time, false);
        if self.bubble_line.is_some() {
            self.bubble_elapsed += dt;
            if self.bubble_elapsed >= BUBBLE_SECS {
                self.bubble_line = None;
                self.bubble_elapsed = 0.0;
                if self.state == State::Clicked {
                    self.state = State::Idle;
                }
            }
        }
        let s = self.anim_strength.clamp(0.0, 2.0);
        let breathe = 0.012 * ((time * 1.6).sin() + 1.0) * s;
        let sx = 1.0 + (spring_x - 1.0) * s - breathe * 0.4;
        let sy = 1.0 + (spring_y - 1.0) * s - breathe;
        let scales = crate::anim::clamp_scales(sx, sy);
        PetFrameParams {
            scales,
            bubble: self.bubble_line.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> Rect {
        Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        }
    }

    #[test]
    fn click_vs_drag_threshold() {
        assert!(is_click(3.0));
        assert!(!is_click(10.0));
    }

    #[test]
    fn click_shows_line_then_hides() {
        let mut p = new_pet(Corner::BottomRight, work(), (256, 256));
        p.on_click(&mut Rng::new(1), &["好呀".to_string()]);
        assert_eq!(p.state, State::Clicked);
        assert_eq!(p.bubble_line.as_deref(), Some("好呀"));
        for _ in 0..((BUBBLE_SECS / 0.016) as usize + 8) {
            p.update(0.016, 0.0);
        }
        assert!(p.bubble_line.is_none());
    }

    #[test]
    fn drag_then_release_snaps_to_corner() {
        let mut p = new_pet(Corner::BottomRight, work(), (256, 256));
        p.on_drag_to((500, 400));
        assert_eq!(p.pos, (500, 400));
        p.on_release(work(), true);
        assert_eq!(p.pos, corner_anchor(Corner::TopLeft, work(), (256, 256)));
    }

    #[test]
    fn empty_lines_fallback_to_default() {
        let mut p = new_pet(Corner::BottomRight, work(), (256, 256));
        p.on_click(&mut Rng::new(1), &[]);
        assert!(p.bubble_line.is_some());
    }

    #[test]
    fn drag_clears_bubble() {
        let mut p = new_pet(Corner::BottomRight, work(), (256, 256));
        p.on_click(&mut Rng::new(1), &["好呀".to_string()]);
        assert!(p.bubble_line.is_some());
        p.on_drag_to((100, 100));
        assert!(p.bubble_line.is_none());
    }

    #[test]
    fn anim_strength_zero_flattens_scales() {
        let mut p = new_pet(Corner::BottomRight, work(), (256, 256));
        p.anim_strength = 0.0;
        p.spring.trigger_hop();
        let out = p.update(0.016, 1.0);
        assert_eq!(out.scales, (1.0, 1.0));
    }

    #[test]
    fn idle_scales_never_exceed_one() {
        let mut p = new_pet(Corner::BottomRight, work(), (256, 256));
        let mut t = 0.0f32;
        while t < 10.0 {
            let out = p.update(0.016, t);
            assert!(out.scales.0 <= 1.0001, "scale_x {} at t {t}", out.scales.0);
            assert!(out.scales.1 <= 1.0001, "scale_y {} at t {t}", out.scales.1);
            t += 0.016;
        }
    }

    #[test]
    fn hover_enter_stretches_without_state_change() {
        let mut p = new_pet(Corner::BottomRight, work(), (256, 256));
        p.state = State::Clicked;
        p.bubble_line = Some("好呀".into());
        p.on_hover_enter();
        assert_eq!(p.state, State::Clicked);
        assert_eq!(p.bubble_line.as_deref(), Some("好呀"));
        assert_eq!(p.spring.scale_x, 0.88);
        assert_eq!(p.spring.scale_y, 1.14);
    }

    #[test]
    fn release_pos_fixed_or_snap() {
        let w = work();
        let size = (256u32, 256u32);
        assert_eq!(release_pos((500, 400), size, w, true, true), (500, 400));
        assert_eq!(
            release_pos((500, 400), size, w, true, false),
            corner_anchor(Corner::TopLeft, w, size)
        );
        assert_eq!(release_pos((500, 400), size, w, false, false), (500, 400));
    }

    #[test]
    fn resolve_start_pos_prefers_fixed_when_visible() {
        let works = [work()];
        let mut c = crate::config::default_config();
        c.corner = Corner::BottomRight;
        c.pos = Some((100, 80));
        assert_eq!(resolve_start_pos(&c, &works, (256, 256)), (100, 80));
        c.pos = Some((9999, 9999));
        assert_eq!(
            resolve_start_pos(&c, &works, (256, 256)),
            corner_anchor(Corner::BottomRight, work(), (256, 256))
        );
        c.pos = None;
        assert_eq!(
            resolve_start_pos(&c, &works, (256, 256)),
            corner_anchor(Corner::BottomRight, work(), (256, 256))
        );
    }
}
