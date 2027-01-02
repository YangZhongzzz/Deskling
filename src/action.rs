use std::f32::consts::{PI, TAU};

use serde::{Deserialize, Serialize};

use crate::anim::Rng;
use crate::fx::ParticleSystem;

/// All interactive and autonomous actions a pet can perform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionKind {
    Hop,
    BigJump,
    Spin,
    SingDance,
    Cuddle,
    Duck,
    Dizzy,
    HeadTilt,
    LookAround,
    Stretch,
    Hum,
    Sleepy,
    WakeUp,
}

impl ActionKind {
    pub fn duration(&self) -> f32 {
        match self {
            Self::Hop => 0.45,
            Self::BigJump => 0.78,
            Self::Spin => 0.72,
            Self::SingDance => 3.2,
            Self::Cuddle => 1.35,
            Self::Duck => 1.05,
            Self::Dizzy => 2.5,
            Self::HeadTilt => 1.55,
            Self::LookAround => 1.85,
            Self::Stretch => 1.6,
            Self::Hum => 2.1,
            Self::Sleepy => f32::INFINITY,
            Self::WakeUp => 0.65,
        }
    }

    pub fn is_looping(&self) -> bool {
        matches!(self, Self::Sleepy)
    }

    /// Whether this action is a full 360-degree spin (should not stop mid-rotation at low anim_strength).
    pub fn is_full_spin(&self) -> bool {
        matches!(self, Self::Spin)
    }

    /// Picks a gentle autonomous idle micro-action.
    pub fn pick_idle(rng: &mut Rng) -> Self {
        match rng.next_u32() % 5 {
            0 => Self::Hop,
            1 => Self::HeadTilt,
            2 => Self::LookAround,
            3 => Self::Stretch,
            _ => Self::Hum,
        }
    }

    /// Optional personality line for expressive user-triggered actions.
    pub fn reaction_line(&self, rng: &mut Rng) -> Option<&'static str> {
        let pool: &[&str] = match self {
            Self::BigJump => &["起飞咯！", "好高呀 ♪", "跳得更高一点~"],
            Self::Spin => &["转圈圈 ♪", "看我转一圈！", "呼啦~ ✦"],
            Self::SingDance => &["♪ 啦啦啦~", "为你唱一首歌 ♪", "跟着节拍晃起来 ♪"],
            Self::Cuddle => &["好舒服~", "贴贴 ♡", "再来摸摸头 ♪"],
            Self::Duck => &["躲起来咯…", "缩成一团！", "看不见我~"],
            Self::Dizzy => &["天旋地转啦…", "别晃啦要晕了！", "好多小星星…"],
            Self::Sleepy => &["有点困了…", "打个小盹… zzZ", "眯一会儿~"],
            Self::WakeUp => &["唔…我没睡着！", "醒来啦 ♪", "诶？叫我吗？"],
            _ => return None,
        };
        Some(pool[(rng.next_u32() as usize) % pool.len()])
    }
}

/// 2D procedural transform applied around the sprite's bottom-center anchor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteTransform {
    pub scale_x: f32,
    pub scale_y: f32,
    /// Horizontal translation in base-sprite pixels (128px grid).
    pub offset_x: f32,
    /// Vertical translation in base-sprite pixels (negative = upward).
    pub offset_y: f32,
    /// Clockwise rotation in radians around pivot.
    pub rotation_rad: f32,
    /// Horizontal mirror flip.
    pub flip_x: bool,
    /// Rotate/scale around sprite center instead of bottom-center (used for full 360° spins).
    pub center_pivot: bool,
}

impl Default for SpriteTransform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl SpriteTransform {
    pub const IDENTITY: Self = Self {
        scale_x: 1.0,
        scale_y: 1.0,
        offset_x: 0.0,
        offset_y: 0.0,
        rotation_rad: 0.0,
        flip_x: false,
        center_pivot: false,
    };

    pub fn is_simple_squash(&self) -> bool {
        self.offset_x.abs() < 0.01
            && self.offset_y.abs() < 0.01
            && self.rotation_rad.abs() < 0.002
            && !self.flip_x
            && self.scale_x <= 1.0001
            && self.scale_y <= 1.0001
    }
}

#[derive(Debug, Clone)]
pub struct ActiveAction {
    pub kind: ActionKind,
    pub elapsed: f32,
    pub duration: f32,
    fx_timer: f32,
    direction: f32,
}

impl ActiveAction {
    pub fn start(kind: ActionKind, rng: &mut Rng, fx: &mut ParticleSystem) -> Self {
        let direction = if rng.next_u32() % 2 == 0 { 1.0 } else { -1.0 };
        match kind {
            ActionKind::BigJump => fx.spawn_sparkles(rng, 4),
            ActionKind::Spin => {
                fx.spawn_sparkles(rng, 4);
                fx.spawn_notes(rng, 2);
            }
            ActionKind::SingDance => fx.spawn_notes(rng, 2),
            ActionKind::Cuddle => fx.spawn_hearts(rng, 3),
            ActionKind::Dizzy => fx.spawn_dizzy_stars(kind.duration()),
            ActionKind::Hum => fx.spawn_notes(rng, 1),
            ActionKind::Sleepy => fx.spawn_zzz(rng),
            ActionKind::WakeUp => fx.spawn_exclaim(),
            ActionKind::Duck => fx.spawn_sweat(),
            _ => {}
        }
        Self {
            kind,
            elapsed: 0.0,
            duration: kind.duration(),
            fx_timer: 0.0,
            direction,
        }
    }

    /// Advances the action and emits periodic particles. Returns `true` while still active.
    pub fn step(&mut self, dt: f32, rng: &mut Rng, fx: &mut ParticleSystem) -> bool {
        self.elapsed += dt;
        self.fx_timer += dt;

        match self.kind {
            ActionKind::SingDance => {
                if self.fx_timer >= 0.58 {
                    self.fx_timer = 0.0;
                    fx.spawn_notes(rng, 1);
                }
            }
            ActionKind::Cuddle => {
                if self.fx_timer >= 0.45 {
                    self.fx_timer = 0.0;
                    fx.spawn_hearts(rng, 1);
                }
            }
            ActionKind::Hum => {
                if self.fx_timer >= 0.95 {
                    self.fx_timer = 0.0;
                    fx.spawn_notes(rng, 1);
                }
            }
            ActionKind::Sleepy => {
                if self.fx_timer >= 1.7 {
                    self.fx_timer = 0.0;
                    fx.spawn_zzz(rng);
                }
            }
            _ => {}
        }

        self.kind.is_looping() || self.elapsed < self.duration
    }

    /// Evaluates the procedural transform for the current timestamp.
    pub fn sample(&self) -> SpriteTransform {
        let t = if self.kind.is_looping() {
            self.elapsed
        } else {
            (self.elapsed / self.duration.max(0.001)).clamp(0.0, 1.0)
        };

        match self.kind {
            ActionKind::Hop => {
                let jump = (t * PI).sin();
                let stretch = if t < 0.18 {
                    -0.10 * (t / 0.18)
                } else if t < 0.78 {
                    0.09 * ((t - 0.18) / 0.60 * PI).sin()
                } else {
                    -0.11 * ((t - 0.78) / 0.22 * PI).sin()
                };
                SpriteTransform {
                    scale_x: 1.0 - stretch * 0.7,
                    scale_y: 1.0 + stretch,
                    offset_x: 0.0,
                    offset_y: -14.0 * jump,
                    rotation_rad: 0.05 * self.direction * (t * TAU).sin(),
                    flip_x: false,
                    center_pivot: false,
                }
            }
            ActionKind::BigJump => {
                if t < 0.15 {
                    // Anticipation crouch
                    let p = t / 0.15;
                    SpriteTransform {
                        scale_x: 1.0 + 0.15 * p,
                        scale_y: 1.0 - 0.18 * p,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        rotation_rad: 0.0,
                        flip_x: false,
                        center_pivot: false,
                    }
                } else if t < 0.80 {
                    // Parabolic arc
                    let p = (t - 0.15) / 0.65;
                    let arc = 4.0 * p * (1.0 - p);
                    let stretch = (p * PI).sin() * 0.14;
                    SpriteTransform {
                        scale_x: 1.0 - stretch * 0.65,
                        scale_y: 1.0 + stretch,
                        offset_x: 0.0,
                        offset_y: -34.0 * arc,
                        rotation_rad: self.direction * 0.12 * (p * TAU).sin(),
                        flip_x: false,
                        center_pivot: false,
                    }
                } else {
                    // Soft landing squash
                    let p = (t - 0.80) / 0.20;
                    let squash = (p * PI).sin();
                    SpriteTransform {
                        scale_x: 1.0 + 0.16 * squash,
                        scale_y: 1.0 - 0.18 * squash,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        rotation_rad: 0.0,
                        flip_x: false,
                        center_pivot: false,
                    }
                }
            }
            ActionKind::Spin => {
                let eased = t * t * (3.0 - 2.0 * t);
                let arc = (t * PI).sin();
                SpriteTransform {
                    scale_x: 1.0 - 0.06 * arc,
                    scale_y: 1.0 + 0.08 * arc,
                    offset_x: 0.0,
                    offset_y: -20.0 * arc,
                    rotation_rad: eased * TAU * self.direction,
                    flip_x: false,
                    center_pivot: true,
                }
            }
            ActionKind::SingDance => {
                // 4 joyful rhythmic beats
                let beat = t * 4.0;
                let frac = beat.fract();
                let bounce = (frac * PI).sin();
                let sway = (t * 4.0 * PI).sin();
                let env = if t < 0.08 {
                    t / 0.08
                } else if t > 0.90 {
                    (1.0 - t) / 0.10
                } else {
                    1.0
                };
                SpriteTransform {
                    scale_x: 1.0 + (0.08 * (1.0 - bounce) - 0.05 * bounce) * env,
                    scale_y: 1.0 + (0.09 * bounce - 0.07 * (1.0 - bounce)) * env,
                    offset_x: 9.0 * sway * env,
                    offset_y: -12.0 * bounce * env,
                    rotation_rad: 0.15 * sway * env,
                    flip_x: false,
                    center_pivot: false,
                }
            }
            ActionKind::Cuddle => {
                let env = if t < 0.15 {
                    t / 0.15
                } else if t > 0.80 {
                    (1.0 - t) / 0.20
                } else {
                    1.0
                };
                let sway = (t * 3.0 * TAU).sin();
                SpriteTransform {
                    scale_x: 1.0 + 0.11 * env,
                    scale_y: 1.0 - 0.11 * env,
                    offset_x: 3.5 * sway * env,
                    offset_y: 0.0,
                    rotation_rad: 0.09 * sway * env,
                    flip_x: false,
                    center_pivot: false,
                }
            }
            ActionKind::Duck => {
                if t < 0.22 {
                    let p = t / 0.22;
                    SpriteTransform {
                        scale_x: 1.0 + 0.20 * p,
                        scale_y: 1.0 - 0.26 * p,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        rotation_rad: 0.0,
                        flip_x: false,
                        center_pivot: false,
                    }
                } else if t < 0.78 {
                    let p = (t - 0.22) / 0.56;
                    let wiggle = (p * 3.0 * TAU).sin();
                    SpriteTransform {
                        scale_x: 1.20 + 0.03 * wiggle,
                        scale_y: 0.74 - 0.02 * wiggle,
                        offset_x: 2.0 * wiggle,
                        offset_y: 0.0,
                        rotation_rad: 0.04 * wiggle,
                        flip_x: false,
                        center_pivot: false,
                    }
                } else {
                    // Pop back up
                    let p = (t - 0.78) / 0.22;
                    let pop = (p * PI).sin();
                    SpriteTransform {
                        scale_x: 1.20 * (1.0 - p) + (1.0 - 0.08 * pop) * p,
                        scale_y: 0.74 * (1.0 - p) + (1.0 + 0.12 * pop) * p,
                        offset_x: 0.0,
                        offset_y: -10.0 * pop,
                        rotation_rad: 0.0,
                        flip_x: false,
                        center_pivot: false,
                    }
                }
            }
            ActionKind::Dizzy => {
                let damp = (1.0 - t).powf(0.75);
                let osc = (t * 5.0 * TAU).sin();
                let wobble = (t * 2.5 * TAU).cos();
                SpriteTransform {
                    scale_x: 1.0 + 0.06 * osc * damp,
                    scale_y: 1.0 - 0.06 * osc * damp,
                    offset_x: 10.0 * wobble * damp,
                    offset_y: -3.0 * osc.abs() * damp,
                    rotation_rad: 0.22 * osc * damp,
                    flip_x: false,
                    center_pivot: false,
                }
            }
            ActionKind::HeadTilt => {
                let angle = if t < 0.22 {
                    (t / 0.22) * 0.14
                } else if t < 0.72 {
                    0.14 + 0.02 * ((t - 0.22) / 0.50 * PI).sin()
                } else {
                    ((1.0 - t) / 0.28) * 0.14
                };
                SpriteTransform {
                    scale_x: 1.0,
                    scale_y: 1.0 + 0.02 * (t * PI).sin(),
                    offset_x: 2.0 * self.direction * (t * PI).sin(),
                    offset_y: 0.0,
                    rotation_rad: angle * self.direction,
                    flip_x: false,
                    center_pivot: false,
                }
            }
            ActionKind::LookAround => {
                let flipped = (0.18..0.80).contains(&t);
                let hop1 = if t < 0.22 {
                    (t / 0.22 * PI).sin()
                } else if t > 0.76 {
                    ((t - 0.76) / 0.24 * PI).sin()
                } else {
                    0.0
                };
                SpriteTransform {
                    scale_x: 1.0 - 0.04 * hop1,
                    scale_y: 1.0 + 0.06 * hop1,
                    offset_x: 0.0,
                    offset_y: -6.0 * hop1,
                    rotation_rad: if flipped { 0.04 * self.direction } else { 0.0 },
                    flip_x: flipped,
                    center_pivot: false,
                }
            }
            ActionKind::Stretch => {
                if t < 0.58 {
                    let p = (t / 0.58 * PI * 0.5).sin();
                    SpriteTransform {
                        scale_x: 1.0 - 0.09 * p,
                        scale_y: 1.0 + 0.15 * p,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        rotation_rad: 0.05 * (t / 0.58 * TAU).sin(),
                        flip_x: false,
                        center_pivot: false,
                    }
                } else {
                    let p = (t - 0.58) / 0.42;
                    let ease_down = (p * PI).sin();
                    SpriteTransform {
                        scale_x: 1.0 + 0.09 * ease_down,
                        scale_y: 1.0 - 0.10 * ease_down,
                        offset_x: 0.0,
                        offset_y: 0.0,
                        rotation_rad: 0.0,
                        flip_x: false,
                        center_pivot: false,
                    }
                }
            }
            ActionKind::Hum => {
                let env = (t * PI).sin();
                let nod = (t * 3.0 * TAU).sin();
                SpriteTransform {
                    scale_x: 1.0 + 0.03 * nod.abs() * env,
                    scale_y: 1.0 - 0.04 * nod.abs() * env,
                    offset_x: 2.5 * nod * env,
                    offset_y: -3.0 * nod.abs() * env,
                    rotation_rad: 0.07 * nod * env,
                    flip_x: false,
                    center_pivot: false,
                }
            }
            ActionKind::Sleepy => {
                let slow_breath = (t * 1.15).sin();
                let nod = ((t * 0.75).sin()).max(0.0);
                SpriteTransform {
                    scale_x: 1.03 + 0.025 * slow_breath,
                    scale_y: 0.93 - 0.035 * slow_breath - 0.025 * nod,
                    offset_x: 0.0,
                    offset_y: 0.0,
                    rotation_rad: 0.07 + 0.05 * nod,
                    flip_x: false,
                    center_pivot: false,
                }
            }
            ActionKind::WakeUp => {
                let hop = (t * PI).sin();
                let jitter = (t * 4.0 * TAU).sin() * (1.0 - t);
                SpriteTransform {
                    scale_x: 1.0 - 0.08 * hop,
                    scale_y: 1.0 + 0.14 * hop,
                    offset_x: 3.0 * jitter,
                    offset_y: -16.0 * hop,
                    rotation_rad: 0.08 * jitter,
                    flip_x: false,
                    center_pivot: false,
                }
            }
        }
    }
}

/// Result of classifying a left-click rhythm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickKind {
    Single,
    Double,
    RapidCombo,
}

#[derive(Debug, Clone, Default)]
pub struct ClickTracker {
    last_click_time: Option<f32>,
    combo_count: u32,
    combo_window_start: f32,
}

impl ClickTracker {
    pub fn record_click(&mut self, time: f32) -> ClickKind {
        let is_double = self
            .last_click_time
            .is_some_and(|prev| time - prev <= 0.40 && time >= prev);

        if time - self.combo_window_start > 2.0 || self.last_click_time.is_none() {
            self.combo_window_start = time;
            self.combo_count = 1;
        } else {
            self.combo_count += 1;
        }
        self.last_click_time = Some(time);

        if self.combo_count >= 5 {
            self.combo_count = 0;
            ClickKind::RapidCombo
        } else if is_double {
            ClickKind::Double
        } else {
            ClickKind::Single
        }
    }
}

/// Detects gentle back-and-forth mouse rubbing over the pet (petting / head rub).
#[derive(Debug, Clone, Default)]
pub struct RubDetector {
    last_x: Option<f32>,
    last_dir: i8,
    reversals: u32,
    travel: f32,
    window_start: f32,
    last_trigger_time: f32,
}

impl RubDetector {
    pub fn reset(&mut self) {
        self.last_x = None;
        self.last_dir = 0;
        self.reversals = 0;
        self.travel = 0.0;
    }

    /// Feed normalized X (`-1.0..=1.0` across the pet width) and timestamp.
    /// Returns `true` when a petting gesture is recognized.
    pub fn feed(&mut self, norm_x: f32, time: f32) -> bool {
        let Some(prev_x) = self.last_x else {
            self.last_x = Some(norm_x);
            self.window_start = time;
            return false;
        };
        let dx = norm_x - prev_x;
        if dx.abs() < 0.035 {
            return false;
        }
        self.last_x = Some(norm_x);

        if time - self.window_start > 1.3 {
            self.window_start = time;
            self.reversals = 0;
            self.travel = 0.0;
        }
        self.travel += dx.abs();

        let dir = if dx > 0.0 { 1 } else { -1 };
        if self.last_dir != 0 && dir != self.last_dir {
            self.reversals += 1;
        }
        self.last_dir = dir;

        if self.reversals >= 3 && self.travel >= 0.65 && (time - self.last_trigger_time) >= 1.1 {
            self.reversals = 0;
            self.travel = 0.0;
            self.last_trigger_time = time;
            return true;
        }
        false
    }
}

/// Tracks pendulum swing and rapid horizontal shake while dragging the pet.
#[derive(Debug, Clone, Default)]
pub struct DragPhysics {
    last_x: Option<i32>,
    last_time: f32,
    swing_angle: f32,
    swing_vel: f32,
    last_dir: i8,
    shake_reversals: u32,
    shake_window_start: f32,
    shaken_dizzy: bool,
}

impl DragPhysics {
    pub fn begin(&mut self, x: i32, time: f32) {
        self.last_x = Some(x);
        self.last_time = time;
        self.last_dir = 0;
        self.shake_reversals = 0;
        self.shake_window_start = time;
        self.shaken_dizzy = false;
    }

    pub fn on_move(&mut self, x: i32, time: f32) {
        let Some(prev_x) = self.last_x else {
            self.begin(x, time);
            return;
        };
        let dx = x - prev_x;
        let dt = (time - self.last_time).clamp(0.004, 0.1);
        self.last_x = Some(x);
        self.last_time = time;

        // Impulse into pendulum angle opposite to horizontal acceleration
        let vx = dx as f32 / dt;
        let target_impulse = (-vx * 0.00045).clamp(-0.32, 0.32);
        self.swing_vel += (target_impulse - self.swing_angle) * 14.0 * dt;

        // Detect rapid shaking (>= 4 horizontal direction reversals in 1.0s)
        if dx.abs() >= 14 {
            if time - self.shake_window_start > 1.0 {
                self.shake_window_start = time;
                self.shake_reversals = 0;
            }
            let dir = if dx > 0 { 1 } else { -1 };
            if self.last_dir != 0 && dir != self.last_dir {
                self.shake_reversals += 1;
                if self.shake_reversals >= 4 {
                    self.shaken_dizzy = true;
                }
            }
            self.last_dir = dir;
        }
    }

    pub fn step(&mut self, dt: f32, dragging: bool) -> f32 {
        let dt = dt.clamp(0.001, 0.05);
        let k = if dragging { 65.0 } else { 110.0 };
        let damp = if dragging { 7.0 } else { 11.0 };
        let acc = -self.swing_angle * k - self.swing_vel * damp;
        self.swing_vel += acc * dt;
        self.swing_angle = (self.swing_angle + self.swing_vel * dt).clamp(-0.38, 0.38);
        self.swing_angle
    }

    pub fn take_shaken_dizzy(&mut self) -> bool {
        let v = self.shaken_dizzy;
        self.shaken_dizzy = false;
        self.shake_reversals = 0;
        self.last_x = None;
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_tracker_distinguishes_single_double_and_rapid_combo() {
        let mut ct = ClickTracker::default();
        assert_eq!(ct.record_click(1.0), ClickKind::Single);
        assert_eq!(ct.record_click(1.25), ClickKind::Double);
        assert_eq!(ct.record_click(1.50), ClickKind::Double);
        assert_eq!(ct.record_click(1.75), ClickKind::Double);
        assert_eq!(ct.record_click(1.95), ClickKind::RapidCombo);
        assert_eq!(ct.record_click(5.0), ClickKind::Single);
    }

    #[test]
    fn rub_detector_triggers_on_back_and_forth_rub() {
        let mut rd = RubDetector::default();
        let positions = [-0.4, 0.35, -0.35, 0.4, -0.3];
        let mut triggered = false;
        for (i, &x) in positions.iter().enumerate() {
            if rd.feed(x, 2.0 + i as f32 * 0.12) {
                triggered = true;
            }
        }
        assert!(triggered, "back-and-forth hover should trigger petting");
    }

    #[test]
    fn rub_detector_ignores_straight_pass_through() {
        let mut rd = RubDetector::default();
        for (i, x) in [-0.8, -0.4, 0.0, 0.4, 0.8].iter().enumerate() {
            assert!(!rd.feed(*x, 1.0 + i as f32 * 0.1));
        }
    }

    #[test]
    fn drag_physics_detects_rapid_shake() {
        let mut dp = DragPhysics::default();
        dp.begin(500, 1.0);
        let xs = [550, 480, 560, 470, 560, 480];
        for (i, &x) in xs.iter().enumerate() {
            dp.on_move(x, 1.0 + (i + 1) as f32 * 0.08);
        }
        assert!(dp.take_shaken_dizzy());
    }

    #[test]
    fn all_non_looping_actions_complete_and_sample_finite() {
        let actions = [
            ActionKind::Hop,
            ActionKind::BigJump,
            ActionKind::Spin,
            ActionKind::SingDance,
            ActionKind::Cuddle,
            ActionKind::Duck,
            ActionKind::Dizzy,
            ActionKind::HeadTilt,
            ActionKind::LookAround,
            ActionKind::Stretch,
            ActionKind::Hum,
            ActionKind::WakeUp,
        ];
        let mut rng = Rng::new(123);
        let mut fx = ParticleSystem::new();
        for kind in actions {
            let mut a = ActiveAction::start(kind, &mut rng, &mut fx);
            let mut steps = 0;
            while a.step(0.05, &mut rng, &mut fx) {
                let tr = a.sample();
                assert!(tr.scale_x.is_finite() && tr.scale_y.is_finite());
                assert!(tr.offset_x.is_finite() && tr.offset_y.is_finite());
                assert!(tr.rotation_rad.is_finite());
                steps += 1;
                assert!(steps < 200, "{kind:?} did not terminate");
            }
        }
    }
}
