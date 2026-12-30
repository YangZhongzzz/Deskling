use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Corner {
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
}

impl Corner {
    pub fn next(&self) -> Corner {
        match self {
            Corner::BottomRight => Corner::BottomLeft,
            Corner::BottomLeft => Corner::TopRight,
            Corner::TopRight => Corner::TopLeft,
            Corner::TopLeft => Corner::BottomRight,
        }
    }

    #[allow(dead_code)]
    pub fn id(&self) -> &'static str {
        match self {
            Corner::BottomRight => "bottom_right",
            Corner::BottomLeft => "bottom_left",
            Corner::TopRight => "top_right",
            Corner::TopLeft => "top_left",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub scale: u32,
    pub corner: Corner,
    pub lines: Vec<String>,
    pub anim_strength: f32,
    pub snap_to_corner: bool,
    pub hide_on_fullscreen: bool,
    #[serde(default)]
    pub pos: Option<(i32, i32)>,
    #[serde(default)]
    pub auto_start: bool,
}

pub fn default_config() -> Config {
    Config {
        scale: 2,
        corner: Corner::BottomRight,
        lines: vec![
            "我在呢".to_string(),
            "♪".to_string(),
            "怎么了？".to_string(),
            "歇一歇吧".to_string(),
        ],
        anim_strength: 1.0,
        snap_to_corner: true,
        hide_on_fullscreen: true,
        pos: None,
        auto_start: false,
    }
}

pub fn validate(mut c: Config) -> Config {
    c.scale = c.scale.clamp(1, 4);
    c.anim_strength = c.anim_strength.clamp(0.0, 2.0);
    c
}

pub fn config_path() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("qingge-pet")
            .join("config.toml")
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("qingge-pet")
            .join("config.toml")
    }
}

pub fn load_config() -> Config {
    load_config_from(&config_path())
}

pub fn load_config_from(path: &Path) -> Config {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return default_config(),
    };
    match toml::from_str::<Config>(&text) {
        Ok(c) => validate(c),
        Err(_) => default_config(),
    }
}

pub fn save_config(cfg: &Config) -> Result<(), String> {
    save_config_to(cfg, &config_path())
}

pub fn save_config_to(cfg: &Config, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = toml::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_validate() {
        let c = default_config();
        assert_eq!(c.scale, 2);
        assert_eq!(c.corner, Corner::BottomRight);
        assert_eq!(c.lines.len(), 4);
        let v = validate(Config {
            scale: 99,
            anim_strength: 99.0,
            ..default_config()
        });
        assert_eq!(v.scale, 4);
        assert_eq!(v.anim_strength, 2.0);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("qingge-pet-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let c = default_config();
        save_config_to(&c, &path).unwrap();
        let loaded = load_config_from(&path);
        assert_eq!(loaded.lines, c.lines);
        assert_eq!(loaded.corner, c.corner);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_defaults_pos_none_autostart_off() {
        let c = default_config();
        assert_eq!(c.pos, None);
        assert!(!c.auto_start);
    }

    #[test]
    fn old_config_without_new_fields_uses_defaults() {
        let dir = std::env::temp_dir().join(format!("qingge-pet-old-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(
            &path,
            r#"
scale = 3
corner = "top_right"
lines = ["好呀"]
anim_strength = 0.5
snap_to_corner = false
hide_on_fullscreen = true
"#,
        )
        .unwrap();
        let c = load_config_from(&path);
        assert_eq!(c.scale, 3);
        assert_eq!(c.corner, Corner::TopRight);
        assert_eq!(c.pos, None);
        assert!(!c.auto_start);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn roundtrip_pos_and_autostart() {
        let dir = std::env::temp_dir().join(format!("qingge-pet-rt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let mut c = default_config();
        c.pos = Some((120, 300));
        c.auto_start = true;
        save_config_to(&c, &path).unwrap();
        let loaded = load_config_from(&path);
        assert_eq!(loaded.pos, Some((120, 300)));
        assert!(loaded.auto_start);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
