# 晴歌桌宠：悬停样式 + 像素风设置页 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 给桌宠加悬停淡蓝光晕 + 细描边 + 进入轻弹，并新增像素风自绘设置页（大小/台词/动画强度/开机自启/位置/退出），改动即时保存、重启按配置恢复。

**Architecture:** 在现有 Rust 单二进制上扩展：新增纯逻辑模块 `hover.rs`（光晕生成）与 `settings.rs`（设置面板模型，可 Linux 测试）；新增 `#[cfg(windows)]` 的 `autostart.rs`（注册表）与 `settings_win.rs`（Win32 自绘面板）；扩展 `config/frame/pet/window/geom/sprite`。纯逻辑 `cargo test` 验证，窗口/注册表/输入法交叉编译后由用户在 Windows 目验。

**Tech Stack:** Rust stable（≥1.88，edition 2021）；crates 同现有：image/fontdue/toml/serde/windows 0.58（仅新增 feature `Win32_System_Registry`）。

**Spec:** [docs/superpowers/specs/2026-12-30-qingge-pet-settings-hover-design.md](../specs/2026-12-30-qingge-pet-settings-hover-design.md)

## Global Constraints

- 平台：交付 Windows x64；开发机 Linux，纯逻辑 `cargo test` 验证，窗口/注册表/输入法交叉编译 + 用户 Windows 目验。
- 轻量：不新增 crate；仅 `windows` 增加 feature `Win32_System_Registry`；`WM_MOUSEHOVER`/`WM_MOUSELEAVE` 常量本地定义（0x02A1/0x02A3），不为此新增 feature。
- 缩放：整数档 1..=4；`HOVER_PAD = 6`（网格像素）；动画强度 0..=2。
- 配置新增字段均带 `#[serde(default)]`：`pos: Option<(i32,i32)>`（默认 None）、`auto_start: bool`（默认 false）；默认 `corner = BottomRight`；老配置文件必须能解析。
- 悬停配色常量：光晕 `GLOW_COLOR = (216,238,252)`、描边 `OUTLINE_COLOR = (191,224,249)`；进入悬停触发 `SquashSpring::trigger_hop()`。
- 开机自启：`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`，值名 `qingge-pet`，数据为带引号的 exe 全路径。
- 设置页入口：宠物右键菜单「设置」；设置页是普通（非分层）`WS_POPUP + WS_EX_TOPMOST` 自绘窗口，台词编辑嵌原生 `EDIT` 子控件。
- 提交：每个任务完成后只按文件路径提交该任务涉及的文件。

## Review Focus

1. 老配置文件缺少 `pos/auto_start` 字段：应回退默认（None/false），不解析失败、不崩溃 —— Task 1 测试 `old_config_without_new_fields_uses_defaults`。
2. 固定位置落在屏幕外（拔显示器/分辨率变化）：启动回退到角落锚点 —— Task 4 测试 `resolve_start_pos_prefers_fixed_when_visible`。
3. 台词编辑产生空列表或空白项：添加时跳过空/纯空白并 trim；空列表点击仍回退默认台词 —— Task 5 测试 `line_ops`，已有 `pet::empty_lines_fallback_to_default` 覆盖点击回退。
4. 大小档位越界（连续点 +/−）：1..=4 循环，不 panic —— Task 5 测试 `size_steps_cycle`。
5. 滑条拖出轨道：值 clamp 到 0..=2 —— Task 5 测试 `slider_value_clamped`。
6. 开机自启 exe 路径含空格：注册表值必须整体带引号 —— Task 6 测试 `run_value_quotes_and_escapes`。

---

### Task 1: 配置扩展（pos / auto_start，向后兼容）

**Files:**
- Modify: `src/config.rs`

**Interfaces:**
- Consumes: 现有 `Corner`、`Config`、`validate`、`load_config_from`、`save_config_to`
- Produces: `Config` 新增 `pub pos: Option<(i32, i32)>`（`#[serde(default)]`）、`pub auto_start: bool`（`#[serde(default)]`）；`validate` 不处理这两个字段

- [ ] **Step 1: 写失败测试**

在 `src/config.rs` 的 `tests` 模块追加：

```rust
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
    std::fs::write(&path, r#"
scale = 3
corner = "top_right"
lines = ["好呀"]
anim_strength = 0.5
snap_to_corner = false
hide_on_fullscreen = true
"#).unwrap();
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
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test config::`
Expected: FAIL（`Config` 无 `pos`/`auto_start` 字段）。

- [ ] **Step 3: 在 `Config` 增加两个带默认值字段**

`Config` 增加 `#[serde(default)] pub pos: Option<(i32, i32)>` 与 `#[serde(default)] pub auto_start: bool`；`default_config()` 里 `pos: None`、`auto_start: false`。`validate` 保持不变（不 clamp 这两个字段）。

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test config::`
Expected: PASS（含既有 `defaults_and_validate`、`save_and_load_roundtrip`）。

- [ ] **Step 5: 提交**

```bash
git add src/config.rs
git commit -m "add pos and auto_start config fields with serde defaults"
```

### Task 2: 最近邻缩放共享 + 悬停光晕生成（hover.rs）

**Files:**
- Modify: `src/sprite.rs`
- Create: `src/hover.rs`
- Modify: `src/main.rs`（`mod` 列表加 `mod hover;`）

**Interfaces:**
- Consumes: `sprite::Sprite`、`sprite::scale_nearest`
- Produces:
  - `sprite::scale_nearest_pixels(pixels: &[u32], width: u32, height: u32, factor: u32) -> (u32, u32, Vec<u32>)`（`scale_nearest` 改为调用它，行为不变）
  - `hover::HOVER_PAD: u32`（= 6）、`hover::GLOW_COLOR: (u8,u8,u8)`（= (216,238,252)）、`hover::OUTLINE_COLOR: (u8,u8,u8)`（= (191,224,249)）
  - `hover::GlowLayer { pub width: u32, pub height: u32, pub pixels: Vec<u32> }`（预乘 ARGB）
  - `hover::build_glow_layer(base: &crate::sprite::Sprite) -> GlowLayer`（尺寸 = base + 2×HOVER_PAD）
  - `hover::scale_glow(glow: &GlowLayer, factor: u32) -> GlowLayer`

- [ ] **Step 1: 写失败测试**

`src/sprite.rs` 测试追加：

```rust
#[test]
fn scale_nearest_pixels_matches_scale_nearest() {
    let s = build_sprite(&synthetic_png(64), 16, 8);
    let a = scale_nearest(&s, 2);
    let (w, h, px) = scale_nearest_pixels(&s.pixels, s.width, s.height, 2);
    assert_eq!((a.width, a.height, a.pixels), (w, h, px));
}
```

新建 `src/hover.rs`，测试：

```rust
fn circle_base() -> crate::sprite::Sprite {
    let w = 16usize;
    let mut px = vec![0u32; w * w];
    for y in 0..w {
        for x in 0..w {
            let dx = x as i32 - 7;
            let dy = y as i32 - 7;
            if dx * dx + dy * dy <= 25 {
                px[y * w + x] = 0xFF_FF_FF_FF;
            }
        }
    }
    crate::sprite::Sprite { width: w as u32, height: w as u32, pixels: px }
}

#[test]
fn glow_sizes_and_transparent_corners() {
    let g = build_glow_layer(&circle_base());
    assert_eq!((g.width, g.height), (16 + 2 * HOVER_PAD, 16 + 2 * HOVER_PAD));
    assert_eq!(g.pixels[0], 0);
    assert_eq!(g.pixels[(g.width - 1) as usize], 0);
    let blue_ish = g.pixels.iter().filter(|&&p| p != 0 && (p & 0xFF) > ((p >> 16) & 0xFF)).count();
    assert!(blue_ish > 0);
}

#[test]
fn scale_glow_nearest_doubles() {
    let g = build_glow_layer(&circle_base());
    let big = scale_glow(&g, 2);
    assert_eq!((big.width, big.height), (g.width * 2, g.height * 2));
    assert_eq!(big.pixels[1 * big.width as usize + 1], g.pixels[0]);
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test hover:: sprite::`
Expected: FAIL（`hover` 模块不存在）。

- [ ] **Step 3: 实现共享缩放与光晕**

`sprite.rs`：抽出 `scale_nearest_pixels`（与现有 `scale_nearest` 同一最近邻算法），`scale_nearest` 调用它。

`hover.rs`：`build_glow_layer` 先取 `base.pixels` 的 alpha>0 轮廓，再向外做 `1..=HOVER_PAD` 的棋盘距离膨胀：紧贴轮廓的第 1 圈用 `OUTLINE_COLOR`、后续圈用 `GLOW_COLOR` 并按距离做 alpha 衰减，其余透明；输出预乘 ARGB。`scale_glow` 调 `sprite::scale_nearest_pixels` 后包成 `GlowLayer`。

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test hover:: sprite::`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add src/sprite.rs src/hover.rs src/main.rs
git commit -m "add hover glow layer and shared nearest scaling"
```

### Task 3: 帧合成加边距与光晕（frame.rs）

**Files:**
- Modify: `src/frame.rs`

**Interfaces:**
- Consumes: `sprite::Sprite`、`bubble::Bubble`、`hover::GlowLayer`、`anim::clamp_scales`、`vendor::squash::apply_squash_nearest`
- Produces: `compose_frame(sprite: &Sprite, bubble: Option<&Bubble>, glow: Option<&GlowLayer>, pad: u32, scale_x: f32, scale_y: f32) -> Frame`

- [ ] **Step 1: 写失败测试（替换 frame.rs 现有测试）**

```rust
#[test]
fn no_bubble_no_glow_no_pad_passthrough() {
    let s = Sprite { width: 8, height: 8, pixels: vec![0xFF_0000_00; 64] };
    let f = compose_frame(&s, None, None, 0, 1.0, 1.0);
    assert_eq!((f.width, f.height), (8, 8));
    assert_eq!(f.pixels, s.pixels);
}

#[test]
fn pad_adds_transparent_margin() {
    let s = Sprite { width: 8, height: 8, pixels: vec![0xFF_11_22_33; 64] };
    let f = compose_frame(&s, None, None, 2, 1.0, 1.0);
    assert_eq!((f.width, f.height), (12, 12));
    assert_eq!(f.pixels[0], 0);
    assert_eq!(f.pixels[(2 * 12 + 2) as usize], 0xFF_11_22_33);
}

#[test]
fn glow_composited_behind_sprite() {
    let s = Sprite { width: 8, height: 8, pixels: vec![0xFF_11_22_33; 64] };
    let mut gp = vec![0u32; 12 * 12];
    gp[0] = 0xFF_99_AA_FF;
    let g = GlowLayer { width: 12, height: 12, pixels: gp };
    let f = compose_frame(&s, None, Some(&g), 2, 1.0, 1.0);
    assert_eq!((f.width, f.height), (12, 12));
    assert_eq!(f.pixels[0], 0xFF_99_AA_FF);
    assert_eq!(f.pixels[(2 * 12 + 2) as usize], 0xFF_11_22_33);
}

#[test]
fn with_bubble_taller_no_pad() {
    let s = Sprite { width: 8, height: 8, pixels: vec![0xFF_0000_00; 64] };
    let b = Bubble { width: 6, height: 4, pixels: vec![0xFF_FF_FF_FF; 24] };
    let f = compose_frame(&s, Some(&b), None, 0, 1.0, 1.0);
    assert_eq!((f.width, f.height), (8, 12));
}

#[test]
fn degenerate_scale_clamped() {
    let s = Sprite { width: 8, height: 8, pixels: vec![0; 64] };
    let f = compose_frame(&s, None, None, 0, 0.0, 100.0);
    assert_eq!((f.width, f.height), (8, 8));
}
```

测试模块顶部加 `use crate::hover::GlowLayer;`。

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test frame::`
Expected: FAIL（签名变化，旧调用不匹配）。

- [ ] **Step 3: 实现新 `compose_frame`**

布局：`width = max(sprite.width + 2*pad, bubble.width)`；`height = bubble_h + sprite.height + 2*pad`；精灵画在 `ox = (width - sprite.width)/2`、`oy = bubble_h + pad`（脚部锚定不变）；光晕（`Some` 时，尺寸应为 sprite + 2*pad）画在 `gx = (width - glow.width)/2`、`gy = bubble_h`；先画光晕再画精灵（精灵像素覆盖重叠区），最后画气泡到顶部居中。沿用现有「非零即写入」的合成方式，不引入真 alpha 混合。

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test frame::`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add src/frame.rs
git commit -m "compose frame with hover glow layer and transparent padding"
```

### Task 4: 宠物悬停轻弹与位置判定（pet.rs + geom.rs）

**Files:**
- Modify: `src/pet.rs`
- Modify: `src/geom.rs`

**Interfaces:**
- Consumes: `config::Config/Corner`、`geom::Rect`、`vendor::squash::SquashSpring`
- Produces:
  - `Pet::on_hover_enter(&mut self)`（触发 `spring.trigger_hop()`，不改 `state`、不清气泡）
  - `pub fn release_pos(pos: (i32,i32), size: (u32,u32), work: Rect, snap: bool, fixed: bool) -> (i32,i32)`
  - `pub fn resolve_start_pos(cfg: &Config, works: &[Rect], size: (u32,u32)) -> (i32,i32)`（放 pet.rs，与 `corner_anchor` 同处，避免 config↔pet 互相依赖）
  - `geom::point_in_rects(p: (i32,i32), rects: &[Rect]) -> bool`

- [ ] **Step 1: 写失败测试**

`src/pet.rs` 测试追加：

```rust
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
    assert_eq!(release_pos((500, 400), size, w, true, false), corner_anchor(Corner::TopLeft, w, size));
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
    assert_eq!(resolve_start_pos(&c, &works, (256, 256)), corner_anchor(Corner::BottomRight, work(), (256, 256)));
    c.pos = None;
    assert_eq!(resolve_start_pos(&c, &works, (256, 256)), corner_anchor(Corner::BottomRight, work(), (256, 256)));
}
```

`src/geom.rs` 测试追加：

```rust
#[test]
fn point_in_rects_multi_monitor() {
    let rects = [
        Rect { x: 0, y: 0, w: 1920, h: 1080 },
        Rect { x: -1920, y: 0, w: 1920, h: 1080 },
    ];
    assert!(point_in_rects((100, 80), &rects));
    assert!(point_in_rects((-100, 80), &rects));
    assert!(!point_in_rects((5000, 80), &rects));
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test pet:: geom::`
Expected: FAIL（函数/方法不存在）。

- [ ] **Step 3: 实现**

- `pet::on_hover_enter`：调 `self.spring.trigger_hop()`。
- `pet::release_pos`：`fixed` 或 `!snap` 时返回 `pos`；否则用 `snap_target` + `corner_from_point` + `corner_anchor` 吸附。
- `pet::resolve_start_pos`：`works` 为空返回 `cfg.pos.unwrap_or((0,0))`；`cfg.pos` 为 `Some(p)` 且 `point_in_rects(p, works)` 则返回 `p`；否则 `corner_anchor(cfg.corner, works[0], size)`。
- `geom::point_in_rects`：`p` 落在任一矩形内（含左/上边、不含右/下边）。

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test pet:: geom::`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add src/pet.rs src/geom.rs
git commit -m "add hover hop, release position, and start position resolution"
```

### Task 5: 设置面板纯逻辑（settings.rs）

**Files:**
- Create: `src/settings.rs`
- Modify: `src/main.rs`（`mod` 列表加 `mod settings;`）

**Interfaces:**
- Consumes: `config::Config/Corner`、`geom::Rect`
- Produces:
  - `pub fn next_scale(scale: u32) -> u32`（1..=4 循环，4→1）
  - `pub fn prev_scale(scale: u32) -> u32`（1→4）
  - `pub fn slider_value(x: i32, track: geom::Rect) -> f32`（0..=2，线性，clamp）
  - `pub fn add_line(lines: &mut Vec<String>, text: &str)`（trim；空/纯空白则 no-op）
  - `pub fn remove_line(lines: &mut Vec<String>, index: usize)`（越界 no-op）
  - `pub fn default_lines() -> Vec<String>`（「我在呢 / ♪ / 怎么了？ / 歇一歇吧」）

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn size_steps_cycle() {
    assert_eq!(next_scale(4), 1);
    assert_eq!(prev_scale(1), 4);
    assert_eq!(next_scale(2), 3);
    assert_eq!(prev_scale(3), 2);
}

#[test]
fn slider_value_clamped() {
    let track = crate::geom::Rect { x: 0, y: 0, w: 100, h: 20 };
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
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test settings::`
Expected: FAIL（模块不存在）。

- [ ] **Step 3: 实现**

按 Interfaces 实现；`slider_value` 用 `track.x ..= track.right()` 线性映射到 0..=2 后 clamp。

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test settings::`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add src/settings.rs src/main.rs
git commit -m "add platform-independent settings model"
```

### Task 6: 开机自启（autostart.rs：纯函数 + Windows 注册表）

**Files:**
- Create: `src/autostart.rs`
- Modify: `Cargo.toml`（windows feature 追加 `Win32_System_Registry`）
- Modify: `src/main.rs`（`mod` 列表加 `mod autostart;`，不加 cfg 门，使纯函数在 Linux 可测）

**Interfaces:**
- Consumes: 无
- Produces:
  - `pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";`
  - `pub const RUN_VALUE: &str = "qingge-pet";`
  - `pub fn run_value_from_path(path: &str) -> String`（整体加双引号，内部双引号翻倍）
  - `#[cfg(windows)] pub fn set_auto_start(enabled: bool) -> Result<(), String>`

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn run_value_quotes_and_escapes() {
    assert_eq!(
        run_value_from_path(r#"C:\Program Files\Qingge\qingge-pet.exe"#),
        "\"C:\\Program Files\\Qingge\\qingge-pet.exe\""
    );
    assert_eq!(
        run_value_from_path(r"C:\Qingge\qingge-pet.exe"),
        "\"C:\\Qingge\\qingge-pet.exe\""
    );
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test autostart::`
Expected: FAIL（模块不存在）。

- [ ] **Step 3: 实现**

- 纯函数 `run_value_from_path`：`format!("\"{}\"", path.replace('"', "\"\""))`。
- `set_auto_start`（仅 Windows）：`GetModuleFileNameW` 取 exe 路径 → `run_value_from_path`；开启时 `RegCreateKeyExW(HKCU, RUN_KEY, ...)` + `RegSetValueExW(RUN_VALUE, REG_SZ, 值字节)`；关闭时 `RegOpenKeyExW` + `RegDeleteValueW`，键/值不存在时视为成功。用 `windows` crate 的 `Win32::System::Registry` 与 `Win32::Foundation::HKEY_CURRENT_USER`。

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test autostart::`
Expected: PASS。

- [ ] **Step 5: 交叉编译检查**

Run: `cargo check --target x86_64-pc-windows-gnu`
Expected: PASS（若目标工具链缺失，按 README 安装 rustup target 与 mingw-w64）。

- [ ] **Step 6: 提交**

```bash
git add src/autostart.rs Cargo.toml src/main.rs
git commit -m "add auto-start registry helper"
```

### Task 7: Windows 设置窗口与宠物窗口联动（settings_win.rs + window.rs + main.rs）

**Files:**
- Create: `src/settings_win.rs`
- Modify: `src/window.rs`
- Modify: `src/main.rs`（加 `#[cfg(windows)] mod settings_win;`）

**Interfaces:**
- Consumes: `settings::*`、`config::*`、`autostart::set_auto_start`、`hover::{HOVER_PAD, build_glow_layer, scale_glow}`、`frame::compose_frame`（新签名）、`pet::{release_pos, resolve_start_pos, Pet}`、`sprite::{scale_nearest, Sprite}`
- Produces（均 `#[cfg(windows)]`）：
  - `settings_win::show(cfg: Config)`
  - `window` 新增 `pub(crate) fn current_config() -> Config`、`pub(crate) fn update_config(new: Config)`、`pub(crate) fn pet_position() -> (i32,i32)`、`pub(crate) fn show_settings()`

调用关系：`window` 菜单「设置」→ `show_settings()` → `settings_win::show(current_config())`；`settings_win` 改动 → 构造新 `Config` → `window::update_config(new)`；「记住当前位置」→ `window::pet_position()` 写入 `pos` 后 `update_config`。

- [ ] **Step 1: window.rs 扩展 App 状态**

`App` 增加 `base_glow: hover::GlowLayer`、`display_glow: hover::GlowLayer`、`hovered: bool`；`run()` 里 `base_glow = build_glow_layer(&base_sprite)`、`display_glow = scale_glow(&base_glow, cfg.scale)`。

- [ ] **Step 2: window.rs 悬停检测**

`run()` 创建窗口后调 `TrackMouseEvent`（`TME_LEAVE`）；`wndproc` 处理 `WM_MOUSEHOVER`(0x02A1)→`hovered=true` + `pet.on_hover_enter()`、`WM_MOUSELEAVE`(0x02A3)→`hovered=false` 并重新 `TrackMouseEvent(TME_LEAVE)`；`WM_MOUSEMOVE` 非拖动时同样重新 `TrackMouseEvent` 以持续跟踪。拖动中不改变 `hovered`。

- [ ] **Step 3: window.rs 渲染接入光晕**

`render` 中计算 `pad = HOVER_PAD * app.cfg.scale`；`glow = if app.hovered { Some(&app.display_glow) } else { None }`；调用 `compose_frame(&app.display_sprite, bubble, glow, pad, params.scales.0, params.scales.1)`；窗口坐标 `win_x = pet_x - pad`、`win_y = pet_y - bubble_h - pad`；创建窗口与 `blit` 的尺寸随帧尺寸（含边距）。

- [ ] **Step 4: window.rs 菜单与共享函数**

- `show_menu` 增加 `(ID_SETTINGS = 4, "设置")` 项；`WM_COMMAND` 匹配 `ID_SETTINGS => show_settings()`。
- `show_settings()`：调用 `crate::settings_win::show(current_config())`。
- `current_config()`：`APP.cfg.clone()`。
- `update_config(new)`：更新 `APP.cfg = new`；重算 `display_sprite = scale_nearest(&base_sprite, cfg.scale)`、`display_glow = scale_glow(&base_glow, cfg.scale)`、`pet.size`、`pet.pos = resolve_start_pos(&cfg, 显示器工作区列表, pet.size)`、`pet.anim_strength = cfg.anim_strength`；`save_config(&cfg)`。
- `pet_position()`：`APP.pet.pos`。

注：`resolve_start_pos` 需要多显示器工作区列表；用 `EnumDisplayMonitors` 收集各显示器工作区，主显示器为第一项（与现有 `work_area()` 对齐）。

- [ ] **Step 5: settings_win.rs 自绘面板**

- `show(cfg)`：若已存在则激活并刷新；否则 `CreateWindowExW(WS_POPUP | WS_EX_TOPMOST, ...)` 建普通非分层窗口，自绘圆角浅色面板；顶部条可拖动窗口、右上自绘关闭按钮。
- 渲染：把面板背景 + 控件先画进内存 DIB（fontdue 栅格化中文标签、自绘矩形/圆角/像素按钮/滑条/开关），`WM_PAINT` 贴到客户区；控件命中用矩形表；滑条用 `SetCapture` + `WM_MOUSEMOVE`。
- 控件与动作映射：大小 `−/+`→`settings::prev_scale/next_scale`；动画滑条→`settings::slider_value`；台词→原生 `EDIT` 子控件 + 「添加」(`settings::add_line`)/「删除」(`settings::remove_line`)/「恢复默认」(`settings::default_lines`)；开机自启开关→`autostart::set_auto_start(v)` 并写 `auto_start=v`；位置→四角按钮（设 `corner`、清 `pos`）+「记住当前位置」（`pos=Some(window::pet_position())`）+「松手后吸回角落」开关（`snap_to_corner`）；退出→`PostQuitMessage(0)`；关闭→销毁设置窗口。
- 每次改动后调用 `window::update_config(new_cfg)`。

- [ ] **Step 6: main.rs 与 Linux 自检**

- `main.rs` 加 `#[cfg(windows)] mod settings_win;`；`window::run(cfg, base, font)` 签名不变（光晕在 window 内构建）。

Run: `cargo test`
Expected: 全绿（settings_win/window 不参与 Linux 编译）。

Run: `cargo run -- --selfcheck`
Expected: 打印精灵与台词气泡尺寸，exit 0。

- [ ] **Step 7: 交叉编译**

Run: `cargo build --release --target x86_64-pc-windows-gnu`
Expected: 生成 `target/x86_64-pc-windows-gnu/release/qingge-pet.exe`。

- [ ] **Step 8: 提交**

```bash
git add src/settings_win.rs src/window.rs src/main.rs
git commit -m "add pixel settings window and hover wiring"
```

### Task 8: 文档与打包验证

**Files:**
- Modify: `README.md`

**Interfaces:**
- Consumes: 无
- Produces: 更新后的使用说明

- [ ] **Step 1: 更新 README**

「运行」补充：悬停出现淡蓝光晕 + 轻弹；右键菜单新增「设置」。「配置」补充新字段 `pos = [x, y]`（可选，固定位置）与 `auto_start = true/false`（默认 false），并说明设置页可图形化调整大小/台词/动画/位置/开机自启，改动即时保存。

- [ ] **Step 2: 全量验证**

Run: `cargo test`
Expected: 全绿。

Run: `cargo build --release --target x86_64-pc-windows-gnu && ls -lh target/x86_64-pc-windows-gnu/release/qingge-pet.exe`
Expected: 生成 exe，大小远小于 Electron 产物。

- [ ] **Step 3: 提交**

```bash
git add README.md
git commit -m "document settings page, hover style, and new config fields"
```

---

## Self-Review 备注

- 覆盖核对：spec 的悬停（Task 2/3/4/7）、像素设置页与六类设置项（Task 5/6/7）、位置四角+记住当前位置（Task 1/4/7）、开机自启（Task 6）、启动默认右下角+重启恢复（Task 1/4/7）、轻量与向后兼容（Global Constraints / Task 1）均有对应任务与测试/验收。
- 类型一致性：`compose_frame` 新签名在 Task 3 定义、Task 7 使用；`resolve_start_pos`/`release_pos` 在 Task 4 定义、Task 7 使用；`settings::*` 在 Task 5 定义、Task 7 使用；`run_value_from_path` 在 Task 6 定义并被 `set_auto_start` 使用。
- Review Focus 六条均已落到对应任务的测试步骤（第 6 条为纯函数测试，第 2 条为 pet 测试）。
- 依赖方向：`config` 不依赖 `pet`（位置解析放 pet.rs），避免模块互相依赖；`autostart` 纯函数在 Linux 可测，注册表部分仅 Windows 编译。
