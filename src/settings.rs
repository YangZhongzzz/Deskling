use serde::{Deserialize, Serialize};

use crate::action::ActionKind;
use crate::config::{default_lines, Corner, PetConfig};

pub const LINE_MAX_CHARS: usize = 511;
pub const NAME_MAX_CHARS: usize = 24;

#[allow(dead_code)]
pub const ANIMATION_STEPS: isize = 200;

#[allow(dead_code)]
pub fn animation_step(value: f32) -> isize {
    (value.clamp(0.0, 2.0) * ANIMATION_STEPS as f32 / 2.0).round() as isize
}

#[allow(dead_code)]
pub fn animation_value(step: isize) -> f32 {
    step.clamp(0, ANIMATION_STEPS) as f32 * 2.0 / ANIMATION_STEPS as f32
}

#[derive(Debug, Clone, PartialEq)]
pub enum PetChange {
    Rename(String),
    SetScale(u32),
    #[allow(dead_code)]
    ScaleDown,
    #[allow(dead_code)]
    ScaleUp,
    Animation(f32),
    Corner(Corner),
    RememberPosition,
    Snap(bool),
    HideOnFullscreen(bool),
    IdleActions(bool),
    AddLine(String),
    RemoveLine(usize),
    ResetLines,
}

impl PetChange {
    pub fn apply(self, pet: &mut PetConfig, position: (i32, i32)) {
        match self {
            Self::Rename(name) => rename_pet(pet, &name),
            Self::SetScale(scale) => pet.scale = scale.clamp(1, 4),
            Self::ScaleDown => pet.scale = prev_scale(pet.scale),
            Self::ScaleUp => pet.scale = next_scale(pet.scale),
            Self::Animation(value) => {
                pet.anim_strength = (value.clamp(0.0, 2.0) * 100.0).round() / 100.0;
            }
            Self::Corner(corner) => {
                pet.corner = corner;
                pet.pos = None;
            }
            Self::RememberPosition => pet.pos = Some(position),
            Self::Snap(enabled) => pet.snap_to_corner = enabled,
            Self::HideOnFullscreen(enabled) => pet.hide_on_fullscreen = enabled,
            Self::IdleActions(enabled) => pet.idle_actions = enabled,
            Self::AddLine(text) => add_line(&mut pet.lines, &text),
            Self::RemoveLine(index) => remove_line(&mut pet.lines, index),
            Self::ResetLines => pet.lines = default_lines(),
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingsSnapshot {
    pub pet: PetConfig,
    pub auto_start: bool,
    pub avatar_data_url: String,
    pub config_path: String,
    pub app_version: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HostMessage {
    State { snapshot: SettingsSnapshot },
    Toast { level: String, message: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SettingsAction {
    Ready,
    Rename { name: String },
    SetScale { scale: u32 },
    PreviewAnimation { value: f32 },
    SetAnimation { value: f32 },
    SetCorner { corner: Corner },
    RememberPosition,
    SetSnap { enabled: bool },
    SetHideOnFullscreen { enabled: bool },
    SetIdleActions { enabled: bool },
    AddLine { text: String },
    RemoveLine { index: usize },
    ResetLines,
    PreviewLine { text: String },
    PokePet,
    TriggerAction { action: ActionKind },
    SetAutoStart { enabled: bool },
    OpenConfigDir,
    QuitApp,
}

fn rename_pet(pet: &mut PetConfig, raw: &str) {
    let trimmed: String = raw.trim().chars().take(NAME_MAX_CHARS).collect();
    if !trimmed.is_empty() {
        pet.name = trimmed;
    }
}

fn next_scale(scale: u32) -> u32 {
    if scale >= 4 {
        1
    } else {
        scale + 1
    }
}

fn prev_scale(scale: u32) -> u32 {
    if scale <= 1 {
        4
    } else {
        scale - 1
    }
}

fn add_line(lines: &mut Vec<String>, text: &str) {
    let trimmed: String = text.trim().chars().take(LINE_MAX_CHARS).collect();
    if !trimmed.is_empty() {
        lines.push(trimmed);
    }
}

fn remove_line(lines: &mut Vec<String>, index: usize) {
    if index < lines.len() {
        lines.remove(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_pet_config;

    #[test]
    fn size_steps_cycle_and_direct_set() {
        let mut pet = default_pet_config();
        PetChange::ScaleUp.apply(&mut pet, (0, 0));
        assert_eq!(pet.scale, 3);
        pet.scale = 4;
        PetChange::ScaleUp.apply(&mut pet, (0, 0));
        assert_eq!(pet.scale, 1);
        PetChange::ScaleDown.apply(&mut pet, (0, 0));
        assert_eq!(pet.scale, 4);
        PetChange::SetScale(99).apply(&mut pet, (0, 0));
        assert_eq!(pet.scale, 4);
        PetChange::SetScale(0).apply(&mut pet, (0, 0));
        assert_eq!(pet.scale, 1);
        PetChange::SetScale(3).apply(&mut pet, (0, 0));
        assert_eq!(pet.scale, 3);
    }

    #[test]
    fn rename_trims_clamps_and_ignores_blank() {
        let mut pet = default_pet_config();
        PetChange::Rename("   ".into()).apply(&mut pet, (0, 0));
        assert_eq!(pet.name, "晴歌");
        PetChange::Rename("  小知更鸟  ".into()).apply(&mut pet, (0, 0));
        assert_eq!(pet.name, "小知更鸟");
        PetChange::Rename("一".repeat(40)).apply(&mut pet, (0, 0));
        assert_eq!(pet.name.chars().count(), NAME_MAX_CHARS);
    }

    #[test]
    fn animation_steps_are_clamped_and_round_trip() {
        assert_eq!(animation_step(-1.0), 0);
        assert_eq!(animation_step(0.75), 75);
        assert_eq!(animation_step(3.0), 200);
        assert_eq!(animation_value(-1), 0.0);
        assert_eq!(animation_value(75), 0.75);
        assert_eq!(animation_value(201), 2.0);
        let mut pet = default_pet_config();
        PetChange::Animation(animation_value(75)).apply(&mut pet, (0, 0));
        assert_eq!(pet.anim_strength, 0.75);
    }

    #[test]
    fn line_ops() {
        let mut pet = default_pet_config();
        pet.lines = vec!["第一条".into(), "第二条".into(), "第三条".into()];
        PetChange::AddLine("   ".into()).apply(&mut pet, (0, 0));
        PetChange::AddLine(" 好呀 ".into()).apply(&mut pet, (0, 0));
        PetChange::RemoveLine(99).apply(&mut pet, (0, 0));
        PetChange::RemoveLine(1).apply(&mut pet, (0, 0));
        assert_eq!(pet.lines, ["第一条", "第三条", "好呀"]);
        PetChange::ResetLines.apply(&mut pet, (0, 0));
        assert_eq!(pet.lines, default_pet_config().lines);
    }

    #[test]
    fn choosing_corner_clears_the_remembered_position_and_fullscreen_toggle() {
        let mut pet = default_pet_config();
        PetChange::RememberPosition.apply(&mut pet, (120, 300));
        assert_eq!(pet.pos, Some((120, 300)));
        PetChange::Corner(Corner::TopLeft).apply(&mut pet, (120, 300));
        assert_eq!(pet.corner, Corner::TopLeft);
        assert_eq!(pet.pos, None);
        PetChange::Snap(false).apply(&mut pet, (0, 0));
        assert!(!pet.snap_to_corner);
        PetChange::HideOnFullscreen(false).apply(&mut pet, (0, 0));
        assert!(!pet.hide_on_fullscreen);
        PetChange::IdleActions(false).apply(&mut pet, (0, 0));
        assert!(!pet.idle_actions);
    }

    #[test]
    fn settings_actions_deserialize_from_json() {
        let a: SettingsAction =
            serde_json::from_str(r#"{"type":"set_scale","scale":3}"#).unwrap();
        assert_eq!(a, SettingsAction::SetScale { scale: 3 });

        let b: SettingsAction =
            serde_json::from_str(r#"{"type":"set_corner","corner":"top_left"}"#).unwrap();
        assert_eq!(b, SettingsAction::SetCorner { corner: Corner::TopLeft });

        let c: SettingsAction =
            serde_json::from_str(r#"{"type":"preview_line","text":"你好"}"#).unwrap();
        assert_eq!(c, SettingsAction::PreviewLine { text: "你好".into() });

        let d: SettingsAction =
            serde_json::from_str(r#"{"type":"rename","name":"小晴"}"#).unwrap();
        assert_eq!(d, SettingsAction::Rename { name: "小晴".into() });

        let e: SettingsAction =
            serde_json::from_str(r#"{"type":"trigger_action","action":"sing_dance"}"#).unwrap();
        assert_eq!(
            e,
            SettingsAction::TriggerAction {
                action: ActionKind::SingDance
            }
        );

        let f: SettingsAction =
            serde_json::from_str(r#"{"type":"set_idle_actions","enabled":false}"#).unwrap();
        assert_eq!(f, SettingsAction::SetIdleActions { enabled: false });
    }
}
