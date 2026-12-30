pub fn next_scale(scale: u32) -> u32 {
    if scale >= 4 {
        1
    } else {
        scale + 1
    }
}

pub fn prev_scale(scale: u32) -> u32 {
    if scale <= 1 {
        4
    } else {
        scale - 1
    }
}

pub fn slider_value(x: i32, track: crate::geom::Rect) -> f32 {
    let span = (track.right() - track.x).max(1) as f32;
    let t = ((x - track.x) as f32 / span).clamp(0.0, 1.0);
    t * 2.0
}

pub fn add_line(lines: &mut Vec<String>, text: &str) {
    let trimmed = text.trim();
    if !trimmed.is_empty() {
        lines.push(trimmed.to_string());
    }
}

pub fn remove_line(lines: &mut Vec<String>, index: usize) {
    if index < lines.len() {
        lines.remove(index);
    }
}

pub fn default_lines() -> Vec<String> {
    vec![
        "我在呢".to_string(),
        "♪".to_string(),
        "怎么了？".to_string(),
        "歇一歇吧".to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_steps_cycle() {
        assert_eq!(next_scale(4), 1);
        assert_eq!(prev_scale(1), 4);
        assert_eq!(next_scale(2), 3);
        assert_eq!(prev_scale(3), 2);
    }

    #[test]
    fn slider_value_clamped() {
        let track = crate::geom::Rect {
            x: 0,
            y: 0,
            w: 100,
            h: 20,
        };
        assert_eq!(slider_value(-10, track), 0.0);
        assert_eq!(slider_value(50, track), 1.0);
        assert_eq!(slider_value(110, track), 2.0);
    }

    #[test]
    fn line_ops() {
        let mut lines = vec!["我在呢".to_string()];
        add_line(&mut lines, "   ");
        assert_eq!(lines.len(), 1);
        add_line(&mut lines, " 好呀 ");
        assert_eq!(lines, vec!["我在呢".to_string(), "好呀".to_string()]);
        remove_line(&mut lines, 99);
        assert_eq!(lines.len(), 2);
        remove_line(&mut lines, 0);
        assert_eq!(lines, vec!["好呀".to_string()]);
        assert_eq!(default_lines().len(), 4);
    }
}
