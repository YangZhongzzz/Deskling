use crate::config::{default_lines, Corner, PetConfig};

pub const ANIMATION_STEPS: isize = 200;

pub fn animation_step(value: f32) -> isize {
    (value.clamp(0.0, 2.0) * ANIMATION_STEPS as f32 / 2.0).round() as isize
}

pub fn animation_value(step: isize) -> f32 {
    step.clamp(0, ANIMATION_STEPS) as f32 * 2.0 / ANIMATION_STEPS as f32
}

pub enum PetChange {
    ScaleDown,
    ScaleUp,
    Animation(f32),
    Corner(Corner),
    RememberPosition,
    Snap(bool),
    AddLine(String),
    RemoveLine(usize),
    ResetLines,
}

impl PetChange {
    pub fn apply(self, pet: &mut PetConfig, position: (i32, i32)) {
        match self {
            Self::ScaleDown => pet.scale = prev_scale(pet.scale),
            Self::ScaleUp => pet.scale = next_scale(pet.scale),
            Self::Animation(value) => pet.anim_strength = value,
            Self::Corner(corner) => {
                pet.corner = corner;
                pet.pos = None;
            }
            Self::RememberPosition => pet.pos = Some(position),
            Self::Snap(enabled) => pet.snap_to_corner = enabled,
            Self::AddLine(text) => add_line(&mut pet.lines, &text),
            Self::RemoveLine(index) => remove_line(&mut pet.lines, index),
            Self::ResetLines => pet.lines = default_lines(),
        }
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
    let trimmed = text.trim();
    if !trimmed.is_empty() {
        lines.push(trimmed.to_string());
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
    fn size_steps_cycle() {
        let mut pet = default_pet_config();
        PetChange::ScaleUp.apply(&mut pet, (0, 0));
        assert_eq!(pet.scale, 3);
        pet.scale = 4;
        PetChange::ScaleUp.apply(&mut pet, (0, 0));
        assert_eq!(pet.scale, 1);
        PetChange::ScaleDown.apply(&mut pet, (0, 0));
        assert_eq!(pet.scale, 4);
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
    fn choosing_corner_clears_the_remembered_position() {
        let mut pet = default_pet_config();
        PetChange::RememberPosition.apply(&mut pet, (120, 300));
        assert_eq!(pet.pos, Some((120, 300)));
        PetChange::Corner(Corner::TopLeft).apply(&mut pet, (120, 300));
        assert_eq!(pet.corner, Corner::TopLeft);
        assert_eq!(pet.pos, None);
        PetChange::Snap(false).apply(&mut pet, (0, 0));
        assert!(!pet.snap_to_corner);
    }
}
