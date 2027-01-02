use crate::action::{
    ActionKind, ActiveAction, ClickKind, ClickTracker, DragPhysics, RubDetector, SpriteTransform,
};
use crate::anim::Rng;
use crate::config::{Corner, PetConfig};
use crate::fx::{ParticleSystem, RenderParticle};
use crate::geom::Rect;
use crate::vendor::squash::SquashSpring;

pub const CLICK_DRAG_THRESHOLD_PX: f32 = 6.0;
pub const BUBBLE_SECS: f32 = 4.0;
pub const SLEEP_INACTIVITY_SECS: f32 = 90.0;

const DEFAULT_LINES: [&str; 4] = ["我在呢", "♪", "怎么了？", "歇一歇吧"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Dragging,
    Clicked,
}

#[derive(Debug, Clone, Copy)]
struct GlideAnim {
    from: (i32, i32),
    to: (i32, i32),
    elapsed: f32,
    duration: f32,
}

#[derive(Debug, Clone)]
pub struct Pet {
    pub state: State,
    pub pos: (i32, i32),
    pub size: (u32, u32),
    pub bubble_line: Option<String>,
    pub anim_strength: f32,
    pub idle_actions: bool,
    bubble_elapsed: f32,
    pub spring: SquashSpring,
    action: Option<ActiveAction>,
    fx: ParticleSystem,
    fx_rng: Rng,
    clicks: ClickTracker,
    rub: RubDetector,
    drag_physics: DragPhysics,
    hover_lean_target: f32,
    hover_lean: f32,
    inactivity_secs: f32,
    glide: Option<GlideAnim>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PetFrameParams {
    pub scales: (f32, f32),
    pub transform: SpriteTransform,
    pub particles: Vec<RenderParticle>,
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

pub fn resolve_start_pos(cfg: &PetConfig, works: &[Rect], size: (u32, u32)) -> (i32, i32) {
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
        idle_actions: true,
        bubble_elapsed: 0.0,
        spring: SquashSpring::default(),
        action: None,
        fx: ParticleSystem::new(),
        fx_rng: Rng::new(0xA5A5_5A5A_1357_2468),
        clicks: ClickTracker::default(),
        rub: RubDetector::default(),
        drag_physics: DragPhysics::default(),
        hover_lean_target: 0.0,
        hover_lean: 0.0,
        inactivity_secs: 0.0,
        glide: None,
    }
}

impl Pet {
    pub fn on_click(&mut self, rng: &mut Rng, lines: &[String]) {
        self.inactivity_secs = 0.0;
        let line = if lines.is_empty() {
            DEFAULT_LINES[(rng.next_u32() as usize) % DEFAULT_LINES.len()].to_string()
        } else {
            lines[(rng.next_u32() as usize) % lines.len()].clone()
        };
        self.speak(line);
    }

    /// Rhythm-aware click handler: wakes from sleep, single click hops & speaks,
    /// double click spins joyfully, rapid 5x clicks make the pet dizzy.
    pub fn on_click_at(&mut self, time: f32, rng: &mut Rng, lines: &[String]) {
        self.inactivity_secs = 0.0;
        self.glide = None;

        if self.is_sleeping() {
            self.trigger_action(ActionKind::WakeUp, rng);
            return;
        }

        match self.clicks.record_click(time) {
            ClickKind::Single => {
                self.on_click(rng, lines);
                self.action = Some(ActiveAction::start(ActionKind::Hop, rng, &mut self.fx));
                self.fx.spawn_sparkles(rng, 2);
            }
            ClickKind::Double => {
                self.trigger_action(ActionKind::Spin, rng);
            }
            ClickKind::RapidCombo => {
                self.trigger_action(ActionKind::Dizzy, rng);
            }
        }
    }

    pub fn on_middle_click(&mut self, rng: &mut Rng) {
        self.inactivity_secs = 0.0;
        self.glide = None;
        self.trigger_action(ActionKind::SingDance, rng);
    }

    pub fn on_wheel(&mut self, delta: i32, rng: &mut Rng) {
        if delta == 0 {
            return;
        }
        self.inactivity_secs = 0.0;
        self.glide = None;
        if self.is_sleeping() {
            self.trigger_action(ActionKind::WakeUp, rng);
            return;
        }
        if delta > 0 {
            self.trigger_action(ActionKind::BigJump, rng);
        } else {
            self.trigger_action(ActionKind::Duck, rng);
        }
    }

    /// Called when the pointer moves over the pet without holding a button.
    /// `norm_x` is `-1.0..=1.0` across width, `norm_y` is `0.0..=1.0` top-to-bottom.
    pub fn on_hover_move(&mut self, norm_x: f32, _norm_y: f32, time: f32, rng: &mut Rng) {
        self.hover_lean_target = (norm_x * 0.065).clamp(-0.075, 0.075);
        if self.rub.feed(norm_x, time) {
            self.inactivity_secs = 0.0;
            let show_line = self.bubble_line.is_none() || self.bubble_elapsed > 2.2;
            self.action = Some(ActiveAction::start(ActionKind::Cuddle, rng, &mut self.fx));
            if show_line {
                if let Some(line) = ActionKind::Cuddle.reaction_line(rng) {
                    self.show_bubble(line.to_string());
                }
            }
        }
    }

    pub fn on_hover_leave(&mut self) {
        self.hover_lean_target = 0.0;
        self.rub.reset();
    }

    pub fn speak(&mut self, line: String) {
        self.inactivity_secs = 0.0;
        self.show_bubble(line);
        self.spring.trigger_land();
    }

    fn show_bubble(&mut self, line: String) {
        let trimmed = line.trim();
        let text = if trimmed.is_empty() {
            "……".to_string()
        } else {
            trimmed.to_string()
        };
        self.bubble_line = Some(text);
        self.bubble_elapsed = 0.0;
        if self.state != State::Dragging {
            self.state = State::Clicked;
        }
    }

    #[allow(dead_code)]
    pub fn hop(&mut self) {
        self.inactivity_secs = 0.0;
        self.spring.trigger_hop();
        let mut rng = self.fx_rng;
        self.action = Some(ActiveAction::start(ActionKind::Hop, &mut rng, &mut self.fx));
        self.fx.spawn_sparkles(&mut rng, 2);
        self.fx_rng = rng;
    }

    pub fn trigger_action(&mut self, kind: ActionKind, rng: &mut Rng) {
        self.inactivity_secs = 0.0;
        self.glide = None;
        self.action = Some(ActiveAction::start(kind, rng, &mut self.fx));
        if let Some(line) = kind.reaction_line(rng) {
            self.show_bubble(line.to_string());
        }
    }

    pub fn trigger_idle_action(&mut self, rng: &mut Rng) {
        if !self.idle_actions
            || self.state != State::Idle
            || self.action.is_some()
            || self.glide.is_some()
        {
            return;
        }
        let kind = ActionKind::pick_idle(rng);
        self.action = Some(ActiveAction::start(kind, rng, &mut self.fx));
    }

    pub fn toggle_sleep(&mut self, rng: &mut Rng) {
        if self.is_sleeping() {
            self.trigger_action(ActionKind::WakeUp, rng);
        } else {
            self.trigger_action(ActionKind::Sleepy, rng);
        }
    }

    pub fn is_sleeping(&self) -> bool {
        matches!(self.action.as_ref().map(|a| a.kind), Some(ActionKind::Sleepy))
    }

    #[allow(dead_code)]
    pub fn current_action(&self) -> Option<ActionKind> {
        self.action.as_ref().map(|a| a.kind)
    }

    pub fn on_drag_start(&mut self, pos: (i32, i32), time: f32) {
        self.inactivity_secs = 0.0;
        self.glide = None;
        self.action = None;
        self.hover_lean_target = 0.0;
        self.drag_physics.begin(pos.0, time);
    }

    pub fn on_drag_to(&mut self, pos: (i32, i32)) {
        self.inactivity_secs = 0.0;
        self.glide = None;
        self.action = None;
        self.pos = pos;
        self.state = State::Dragging;
        self.bubble_line = None;
        self.bubble_elapsed = 0.0;
    }

    pub fn on_drag_move(&mut self, pos: (i32, i32), time: f32) {
        self.on_drag_to(pos);
        self.drag_physics.on_move(pos.0, time);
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

    /// Releases a drag with smooth corner-snap glide and shake-to-dizzy detection.
    /// Returns the final settled position.
    pub fn on_release_smooth(
        &mut self,
        work: Rect,
        snap: bool,
        fixed: bool,
        rng: &mut Rng,
    ) -> (i32, i32) {
        self.inactivity_secs = 0.0;
        self.state = State::Idle;
        let target = release_pos(self.pos, self.size, work, snap, fixed);
        if target != self.pos {
            self.glide = Some(GlideAnim {
                from: self.pos,
                to: target,
                elapsed: 0.0,
                duration: 0.26,
            });
        } else {
            self.spring.trigger_land();
        }
        if self.drag_physics.take_shaken_dizzy() {
            self.action = Some(ActiveAction::start(ActionKind::Dizzy, rng, &mut self.fx));
            if let Some(line) = ActionKind::Dizzy.reaction_line(rng) {
                self.show_bubble(line.to_string());
            }
        }
        target
    }

    pub fn update(&mut self, dt: f32, time: f32) -> PetFrameParams {
        let dt = dt.clamp(0.0, 0.05);

        // Smooth snap-to-corner glide
        let mut glide_hop_y = 0.0f32;
        if let Some(mut g) = self.glide {
            g.elapsed += dt;
            let t = (g.elapsed / g.duration).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t).powi(3);
            self.pos = (
                (g.from.0 as f32 + (g.to.0 - g.from.0) as f32 * ease).round() as i32,
                (g.from.1 as f32 + (g.to.1 - g.from.1) as f32 * ease).round() as i32,
            );
            glide_hop_y = -(t * std::f32::consts::PI).sin() * 14.0;
            if t >= 1.0 {
                self.pos = g.to;
                self.glide = None;
                self.spring.trigger_land();
            } else {
                self.glide = Some(g);
            }
        }

        let (spring_x, spring_y) = self.spring.step(dt, time, false);
        let drag_angle = self.drag_physics.step(dt, self.state == State::Dragging);
        self.hover_lean += (self.hover_lean_target - self.hover_lean) * (dt * 12.0).min(1.0);

        if let Some(mut act) = self.action.take() {
            if act.step(dt, &mut self.fx_rng, &mut self.fx) {
                self.action = Some(act);
            }
        }
        self.fx.update(dt);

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

        if self.idle_actions
            && self.state == State::Idle
            && self.action.is_none()
            && self.bubble_line.is_none()
            && self.glide.is_none()
        {
            self.inactivity_secs += dt;
            if self.inactivity_secs >= SLEEP_INACTIVITY_SECS {
                let mut rng = self.fx_rng;
                self.action = Some(ActiveAction::start(
                    ActionKind::Sleepy,
                    &mut rng,
                    &mut self.fx,
                ));
                self.fx_rng = rng;
            }
        }

        let s = self.anim_strength.clamp(0.0, 2.0);
        if s <= 0.001 {
            return PetFrameParams {
                scales: (1.0, 1.0),
                transform: SpriteTransform::IDENTITY,
                particles: Vec::new(),
                bubble: self.bubble_line.clone(),
            };
        }

        let (transform, scales) = if self.state == State::Dragging {
            let sx = (1.0 + (0.94 - 1.0) * s).clamp(0.75, 1.25);
            let sy = (1.0 + (1.06 - 1.0) * s).clamp(0.75, 1.25);
            let rot = (drag_angle * s.min(1.5)).clamp(-0.42, 0.42);
            let tr = SpriteTransform {
                scale_x: sx,
                scale_y: sy,
                offset_x: 0.0,
                offset_y: 0.0,
                rotation_rad: rot,
                flip_x: false,
                center_pivot: false,
            };
            (tr, (sx, sy))
        } else if let Some(act) = &self.action {
            let raw = act.sample();
            let sx = (1.0 + (raw.scale_x - 1.0 + spring_x - 1.0) * s).clamp(0.68, 1.25);
            let sy = (1.0 + (raw.scale_y - 1.0 + spring_y - 1.0) * s).clamp(0.68, 1.25);
            let rot = if act.kind.is_full_spin() {
                if s > 0.05 { raw.rotation_rad } else { 0.0 }
            } else {
                ((raw.rotation_rad + drag_angle * 0.5) * s.min(1.5)).clamp(-0.45, 0.45)
            };
            let tr = SpriteTransform {
                scale_x: sx,
                scale_y: sy,
                offset_x: (raw.offset_x * s).clamp(-48.0, 48.0),
                offset_y: ((raw.offset_y + glide_hop_y) * s).clamp(-56.0, 24.0),
                rotation_rad: rot,
                flip_x: raw.flip_x,
                center_pivot: raw.center_pivot,
            };
            (tr, (sx, sy))
        } else {
            let breathe = 0.012 * ((time * 1.6).sin() + 1.0) * s;
            let sx = 1.0 + (spring_x - 1.0) * s - breathe * 0.4;
            let sy = 1.0 + (spring_y - 1.0) * s - breathe;
            let scales = crate::anim::clamp_scales(sx, sy);
            let rot = ((self.hover_lean + drag_angle * 0.5) * s.min(1.5)).clamp(-0.35, 0.35);
            let tr = SpriteTransform {
                scale_x: scales.0,
                scale_y: scales.1,
                offset_x: 0.0,
                offset_y: (glide_hop_y * s).clamp(-32.0, 12.0),
                rotation_rad: rot,
                flip_x: false,
                center_pivot: false,
            };
            (tr, scales)
        };

        PetFrameParams {
            scales,
            transform,
            particles: self.fx.snapshot(),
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
        assert_eq!(out.transform, SpriteTransform::IDENTITY);
        assert!(out.particles.is_empty());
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
        let mut c = crate::config::default_pet_config();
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

    #[test]
    fn click_rhythm_triggers_hop_spin_and_dizzy() {
        let mut p = new_pet(Corner::BottomRight, work(), (256, 256));
        let mut rng = Rng::new(9);
        let lines = vec!["你好".to_string()];

        p.on_click_at(1.0, &mut rng, &lines);
        assert_eq!(p.current_action(), Some(ActionKind::Hop));

        p.on_click_at(1.2, &mut rng, &lines);
        assert_eq!(p.current_action(), Some(ActionKind::Spin));

        p.on_click_at(1.4, &mut rng, &lines);
        p.on_click_at(1.6, &mut rng, &lines);
        p.on_click_at(1.8, &mut rng, &lines);
        assert_eq!(p.current_action(), Some(ActionKind::Dizzy));
    }

    #[test]
    fn petting_rub_triggers_cuddle_and_hearts() {
        let mut p = new_pet(Corner::BottomRight, work(), (256, 256));
        let mut rng = Rng::new(11);
        for (i, x) in [-0.45f32, 0.4, -0.4, 0.45, -0.35].iter().enumerate() {
            p.on_hover_move(*x, 0.3, 2.0 + i as f32 * 0.12, &mut rng);
        }
        assert_eq!(p.current_action(), Some(ActionKind::Cuddle));
        let out = p.update(0.05, 2.6);
        assert!(!out.particles.is_empty(), "cuddle should emit hearts");
    }

    #[test]
    fn wheel_and_middle_click_trigger_actions() {
        let mut p = new_pet(Corner::BottomRight, work(), (256, 256));
        let mut rng = Rng::new(5);
        p.on_wheel(120, &mut rng);
        assert_eq!(p.current_action(), Some(ActionKind::BigJump));
        p.on_wheel(-120, &mut rng);
        assert_eq!(p.current_action(), Some(ActionKind::Duck));
        p.on_middle_click(&mut rng);
        assert_eq!(p.current_action(), Some(ActionKind::SingDance));
    }

    #[test]
    fn inactivity_enters_sleep_and_click_wakes_up() {
        let mut p = new_pet(Corner::BottomRight, work(), (256, 256));
        let mut rng = Rng::new(3);
        let mut t = 0.0f32;
        while t < SLEEP_INACTIVITY_SECS + 1.0 {
            p.update(0.05, t);
            t += 0.05;
        }
        assert!(p.is_sleeping());

        p.on_click_at(t, &mut rng, &["你好".to_string()]);
        assert_eq!(p.current_action(), Some(ActionKind::WakeUp));
        assert!(!p.is_sleeping());
    }

    #[test]
    fn smooth_release_glides_to_corner_and_shake_causes_dizzy() {
        let mut p = new_pet(Corner::BottomRight, work(), (256, 256));
        let mut rng = Rng::new(19);
        p.on_drag_start((500, 400), 1.0);
        for (i, x) in [560, 480, 570, 470, 560, 475].iter().enumerate() {
            p.on_drag_move((*x, 400), 1.0 + (i + 1) as f32 * 0.08);
        }
        let target = p.on_release_smooth(work(), true, false, &mut rng);
        assert_eq!(target, corner_anchor(Corner::TopLeft, work(), (256, 256)));
        assert_eq!(p.current_action(), Some(ActionKind::Dizzy));
        for i in 0..20 {
            p.update(0.02, 2.0 + i as f32 * 0.02);
        }
        assert_eq!(p.pos, target);
    }

    #[test]
    fn toggle_sleep_idle_actions_and_hover_leave() {
        let mut p = new_pet(Corner::BottomRight, work(), (256, 256));
        let mut rng = Rng::new(23);

        p.idle_actions = false;
        p.trigger_idle_action(&mut rng);
        assert_eq!(p.current_action(), None);

        p.idle_actions = true;
        p.trigger_idle_action(&mut rng);
        assert!(p.current_action().is_some());

        p.toggle_sleep(&mut rng);
        assert!(p.is_sleeping());
        p.toggle_sleep(&mut rng);
        assert_eq!(p.current_action(), Some(ActionKind::WakeUp));

        p.on_hover_move(0.8, 0.4, 1.0, &mut rng);
        p.on_hover_leave();
        for i in 0..30 {
            p.update(0.03, 1.0 + i as f32 * 0.03);
        }
        let out = p.update(0.016, 2.0);
        assert!(out.transform.rotation_rad.abs() < 0.01);
    }
}
