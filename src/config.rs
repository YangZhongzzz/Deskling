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
pub struct AppConfig {
    #[serde(default)]
    pub auto_start: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig { auto_start: false }
    }
}

fn default_pet_id() -> String {
    "qingge".to_string()
}

fn default_pet_name() -> String {
    "晴歌".to_string()
}

fn default_sprite() -> String {
    "qingge".to_string()
}

fn default_scale() -> u32 {
    2
}

fn default_corner() -> Corner {
    Corner::BottomRight
}

fn default_anim_strength() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

pub(crate) fn default_lines() -> Vec<String> {
    vec![
        "我在呢".to_string(),
        "♪".to_string(),
        "怎么了？".to_string(),
        "歇一歇吧".to_string(),
    ]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PetConfig {
    #[serde(default = "default_pet_id")]
    pub id: String,
    #[serde(default = "default_pet_name")]
    pub name: String,
    #[serde(default = "default_sprite")]
    pub sprite: String,
    #[serde(default = "default_scale")]
    pub scale: u32,
    #[serde(default = "default_corner")]
    pub corner: Corner,
    #[serde(default)]
    pub pos: Option<(i32, i32)>,
    #[serde(default = "default_lines")]
    pub lines: Vec<String>,
    #[serde(default = "default_anim_strength")]
    pub anim_strength: f32,
    #[serde(default = "default_true")]
    pub snap_to_corner: bool,
    #[serde(default = "default_true")]
    pub hide_on_fullscreen: bool,
    #[serde(default = "default_true")]
    pub idle_actions: bool,
}

pub fn default_pet_config() -> PetConfig {
    PetConfig {
        id: default_pet_id(),
        name: default_pet_name(),
        sprite: default_sprite(),
        scale: default_scale(),
        corner: default_corner(),
        pos: None,
        lines: default_lines(),
        anim_strength: default_anim_strength(),
        snap_to_corner: true,
        hide_on_fullscreen: true,
        idle_actions: true,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesklingConfig {
    #[serde(default)]
    pub app: AppConfig,
    #[serde(default)]
    pub pets: Vec<PetConfig>,
}

pub fn default_config() -> DesklingConfig {
    DesklingConfig {
        app: AppConfig::default(),
        pets: vec![default_pet_config()],
    }
}

pub fn normalize_pet(mut p: PetConfig) -> PetConfig {
    p.scale = p.scale.clamp(1, 4);
    p.anim_strength = p.anim_strength.clamp(0.0, 2.0);
    if p.sprite != "qingge" {
        p.sprite = "qingge".to_string();
    }
    p
}

pub fn validate(mut c: DesklingConfig) -> DesklingConfig {
    if c.pets.is_empty() {
        c.pets.push(default_pet_config());
    }
    c.pets = c.pets.into_iter().map(normalize_pet).collect();
    c
}

#[allow(dead_code)]
pub fn active_pet(c: &DesklingConfig) -> &PetConfig {
    &c.pets[0]
}

pub fn config_path() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Deskling")
            .join("config.toml")
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("deskling")
            .join("config.toml")
    }
}

pub fn load_config() -> DesklingConfig {
    load_config_from(&config_path())
}

pub fn load_config_from(path: &Path) -> DesklingConfig {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return default_config(),
    };
    match toml::from_str::<DesklingConfig>(&text) {
        Ok(c) => validate(c),
        Err(_) => default_config(),
    }
}

pub fn save_config(cfg: &DesklingConfig) -> Result<(), String> {
    save_config_to(cfg, &config_path())
}

pub fn save_config_to(cfg: &DesklingConfig, path: &Path) -> Result<(), String> {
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
    fn default_config_has_one_qingge_pet() {
        let c = default_config();
        assert!(!c.app.auto_start);
        assert_eq!(c.pets.len(), 1);
        assert_eq!(c.pets[0].id, "qingge");
        assert_eq!(c.pets[0].name, "晴歌");
        assert_eq!(c.pets[0].scale, 2);
    }

    #[test]
    fn empty_or_missing_pets_falls_back() {
        let dir = std::env::temp_dir().join(format!("deskling-empty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "[app]\nauto_start = true\npets = []\n").unwrap();
        let c = load_config_from(&path);
        assert!(c.app.auto_start);
        assert_eq!(c.pets.len(), 1);
        assert_eq!(c.pets[0].id, "qingge");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pet_fields_default_and_validate() {
        let dir = std::env::temp_dir().join(format!("deskling-val-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(
            &path,
            "[[pets]]\nid = \"a\"\nscale = 99\nanim_strength = 99.0\n",
        )
        .unwrap();
        let c = load_config_from(&path);
        assert_eq!(c.pets[0].scale, 4);
        assert_eq!(c.pets[0].anim_strength, 2.0);
        assert_eq!(c.pets[0].name, "晴歌");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_sprite_falls_back() {
        let p = normalize_pet(PetConfig {
            sprite: "nope".into(),
            ..default_pet_config()
        });
        assert_eq!(p.sprite, "qingge");
    }

    #[test]
    fn roundtrip_app_and_pets() {
        let dir = std::env::temp_dir().join(format!("deskling-rt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let mut c = default_config();
        c.app.auto_start = true;
        c.pets[0].pos = Some((120, 300));
        save_config_to(&c, &path).unwrap();
        let loaded = load_config_from(&path);
        assert!(loaded.app.auto_start);
        assert_eq!(loaded.pets[0].pos, Some((120, 300)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn active_pet_prefers_first() {
        let mut c = default_config();
        c.pets.push(default_pet_config());
        assert_eq!(active_pet(&c).id, "qingge");
    }
}
