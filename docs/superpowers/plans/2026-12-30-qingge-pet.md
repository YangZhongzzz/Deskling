# 晴歌桌宠（qingge-pet）实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 构建一个 Windows 桌宠程序：像素风「晴歌」待在屏幕角落、偶尔轻动，点击时弹跳并显示中文台词气泡，可拖拽，最终产物是一个轻量单 exe。

**Architecture:** Rust 单二进制。复用 DIYPets（MIT/Apache-2.0）的 `squash` 与 photo-to-pixel 算法（以 vendored 源码方式引入，不作为 crate 依赖——`diypets` crate 会无条件拖入 eframe/winit/gtk 等重型依赖，破坏轻量目标）；自写中文气泡（fontdue + 内置字体）、Win32 分层窗口（`windows` crate）、宠物状态机与 TOML 配置。纯逻辑模块在 Linux 上 `cargo test` 验证；窗口层交叉编译后由用户在 Windows 上做最终目验。

**Tech Stack:** Rust（stable，≥1.88，edition 2021）；crates：`image 0.25`（仅 png）、`fontdue`、`toml` + `serde`、`windows 0.58`（仅 Windows）；vendored DIYPets `squash.rs` 与 `sprite_ingest` 的 photo-to-pixel 子集。

**Spec:** [docs/superpowers/specs/2026-12-30-qingge-pet-design.md](../specs/2026-12-30-qingge-pet-design.md)

## Global Constraints

- 平台：交付 Windows x64；开发机 Linux，逻辑用 `cargo test` 验证，窗口层仅交叉编译 + 用户 Windows 目验。
- 轻量：不得引入 eframe/egui/winit/gtk/Electron 类重型依赖；允许的依赖仅 image/fontdue/toml/serde/windows。
- 像素化：整数倍缩放 `scale ∈ 1..=4`，默认 2（128 网格 → 256px 显示）；精灵网格默认 128，`max_colors` 默认 32。
- 台词默认 `["我在呢", "♪", "怎么了？", "歇一歇吧"]`；无声音；v1 不做开机自启。
- 默认角落 BottomRight；松手吸附默认开；全屏自动隐藏默认开。
- 配置存 `%APPDATA%\qingge-pet\config.toml`（TOML）。
- 程序名 `qingge-pet`，显示名「晴歌」。
- 许可：vendored DIYPets 代码保留其 MIT 许可头，并写入 CREDITS.md 标注来源。
- 提交：每个任务完成后只按文件路径提交该任务涉及的文件。

## Review Focus

1. 台词列表为空或超长：空列表回退默认台词；超长文本气泡换行/截断不越界 —— Task 3、Task 6 测试。
2. 点击 vs 拖拽判定：鼠标移动 ≤ 6px 算点击，否则算拖拽 —— Task 6 测试。
3. 缩放参数越界：`scale_x/scale_y` 传入 0 或异常大时被 clamp、不 panic —— Task 5 测试。
4. 非整数缩放导致模糊：配置校验 `scale ∈ 1..=4`，非法值回退默认 —— Task 1 测试。
5. 全屏应用遮挡：全屏窗口覆盖显示器时隐藏/暂停宠物 —— Task 7 纯判定测试 + Windows 目验。

---

### Task 1: 工具链 + 脚手架 + 配置与几何

**Files:**
- Create: `Cargo.toml`、`rust-toolchain.toml`、`src/geom.rs`、`src/config.rs`

**Interfaces:**
- Produces: `geom::Rect`、`config::{Config, Corner, default_config, load_config, save_config, load_config_from, save_config_to, validate}`（后续任务全部使用）

- [ ] **Step 1: 安装 Rust 工具链（需 escalation + 网络）**

Run: 用 rustup 安装 stable（`curl https://sh.rustup.rs -sSf | sh -s -- -y --default-toolchain stable`），并 `source "$HOME/.cargo/env"`。
Expected: `rustc --version` 与 `cargo --version` 可用，版本 ≥ 1.88。

- [ ] **Step 2: 写失败测试**

在 `src/geom.rs` 与 `src/config.rs` 中写 `#[cfg(test)]` 测试：

```rust
// geom.rs
#[test] fn corner_and_nearest() {
    let r = Rect { x: 0, y: 0, w: 1920, h: 1080 };
    assert_eq!(r.corner(Corner::BottomRight), (1920, 1080));
    assert_eq!(r.nearest_corner(1700, 900), (1920, 1080));
    assert_eq!(r.nearest_corner(100, 80), (0, 0));
}
// config.rs
#[test] fn defaults_and_validate() {
    let c = default_config();
    assert_eq!(c.scale, 2);
    assert_eq!(c.corner, Corner::BottomRight);
    assert_eq!(c.lines.len(), 4);
    let bad = Config { scale: 99, ..default_config() };
    assert_eq!(validate(bad).scale, 4);
}
#[test] fn save_and_load_roundtrip(tmp: PathBuf) {
    let c = default_config();
    save_config_to(&c, &tmp).unwrap();
    assert_eq!(load_config_from(&tmp).lines, c.lines);
}
```

- [ ] **Step 3: 运行测试确认失败**

Run: `cargo test`
Expected: FAIL（模块/类型不存在）。

- [ ] **Step 4: 实现 `geom.rs` 与 `config.rs`**

`geom.rs`：`pub struct Rect { x:i32, y:i32, w:i32, h:i32 }`，方法 `right()/bottom()/corner(&self, Corner)->(i32,i32)/nearest_corner(&self, x:i32, y:i32)->(i32,i32)`（nearest_corner 取到四角距离最近的角）。
`config.rs`：`pub enum Corner { BottomRight, BottomLeft, TopRight, TopLeft }`（`next()` 循环切换、`id()` 返回 `"bottom_right"` 等）；`pub struct Config { scale:u32, corner:Corner, lines:Vec<String>, anim_strength:f32, snap_to_corner:bool, hide_on_fullscreen:bool }`；`default_config()` 按 Global Constraints 填默认；`validate(c)->Config` clamp `scale` 到 1..=4；`load_config_from(path)->Config`（解析失败或文件缺失回退 default）；`save_config_to(&Config, path)->Result<(),String>`；`config_path()->PathBuf`（Windows 用 `%APPDATA%`，其余用 `~/.config`）；`load_config()/save_config(&Config)` 包装路径版本。TOML 用 `serde` derive。

- [ ] **Step 5: 运行测试确认通过**

Run: `cargo test`
Expected: PASS。

- [ ] **Step 6: 提交**

```bash
git add Cargo.toml rust-toolchain.toml src/geom.rs src/config.rs
git commit -m "scaffold project with config and geometry"
```

### Task 2: 引入 DIYPets 算法 + 精灵生成

**Files:**
- Create: `src/vendor/squash.rs`、`src/vendor/photo_pixel.rs`、`src/sprite.rs`、`CREDITS.md`

**Interfaces:**
- Consumes: 无
- Produces: `sprite::{Sprite, build_sprite, scale_nearest, premultiply}`；`vendor::squash::{SquashSpring, apply_squash_nearest}`；`vendor::photo_pixel::photo_to_pixel_sprite`（Task 5/7 使用）

- [ ] **Step 1: vendor DIYPets 算法**

从 `smresponsibilities/diypets` 的 `src/squash.rs` 复制 `SquashSpring` 与 `apply_squash_nearest`（保留 MIT 头），从 `src/sprite_ingest.rs` 复制 `kuwahara_filter`、`photo_to_pixel_sprite` 及其调用的私有辅助函数（Oklab K-Means 量化、轮廓/去杂边），放进 `src/vendor/`。仅允许依赖 `image` 与 std；在 CREDITS.md 写明来源、许可与上游链接。

- [ ] **Step 2: 写失败测试**

```rust
// sprite.rs
fn synthetic_png(size: u32) -> Vec<u8>; // 用 image 编码一张 64x64、半透明红圆的 PNG
#[test] fn build_sprite_square_and_premultiplied() {
    let s = build_sprite(&synthetic_png(64), 32, 16);
    assert_eq!((s.width, s.height), (32, 32));
    assert_eq!(s.pixels.len(), 32 * 32);
    assert!(s.pixels.iter().any(|&p| (p >> 24) > 0), "some opaque");
    assert!(s.pixels.iter().any(|&p| p == 0), "some transparent");
}
#[test] fn scale_nearest_doubles_grid() {
    let s = build_sprite(&synthetic_png(64), 8, 8);
    let big = scale_nearest(&s, 2);
    assert_eq!((big.width, big.height), (16, 16));
    assert_eq!(big.pixels[1 * 16 + 1], s.pixels[0]); // 2x 最近邻
}
```

- [ ] **Step 3: 运行测试确认失败**

Run: `cargo test sprite::`
Expected: FAIL。

- [ ] **Step 4: 实现 `sprite.rs`**

`pub struct Sprite { width:u32, height:u32, pixels:Vec<u32> }`（预乘 ARGB）。
`build_sprite(png_bytes:&[u8], target_grid:u32, max_colors:usize)->Sprite`：`image::load_from_memory` 解码 → `vendor::photo_pixel::photo_to_pixel_sprite` → `premultiply` 转 `Vec<u32>`。
`premultiply(img:&RgbaImage)->Vec<u32>`：`(a<<24)|(r*a/255<<16)|(g*a/255<<8)|(b*a/255)`。
`scale_nearest(s:&Sprite, factor:u32)->Sprite`：整数倍最近邻放大。
常量 `SPRITE_GRID: u32 = 128`、`MAX_COLORS: usize = 32`。

- [ ] **Step 5: 运行测试确认通过**

Run: `cargo test sprite::`
Expected: PASS。

- [ ] **Step 6: 提交**

```bash
git add src/vendor/squash.rs src/vendor/photo_pixel.rs src/sprite.rs CREDITS.md
git commit -m "vendor diypets squash and photo-to-pixel; add sprite pipeline"
```

### Task 3: 中文台词气泡

**Files:**
- Create: `src/bubble.rs`、`assets/fonts/cjk.ttf`

**Interfaces:**
- Consumes: 无
- Produces: `bubble::{Bubble, load_font, render_bubble}`（Task 5/7 使用）

- [ ] **Step 1: 准备内置 CJK 字体**

将一份允许再分发的中文字体（Noto Sans SC 子集或同类 OFL 像素字体）放入 `assets/fonts/cjk.ttf`，至少覆盖四句默认台词的全部汉字与 ASCII；在 CREDITS.md 记录字体来源与许可。

- [ ] **Step 2: 写失败测试**

```rust
#[test] fn renders_cjk_and_clamps_long_text() {
    let font = load_font();
    let b = render_bubble("我在呢", &font, 2);
    assert!(b.width > 0 && b.height > 0);
    assert_eq!(b.pixels.len(), (b.width * b.height) as usize);
    assert!(b.pixels.iter().any(|&p| (p >> 24) > 0));
    let long = render_bubble("这是一句非常非常非常非常非常非常非常非常长的话", &font, 2);
    assert!(long.width <= 360 && long.height <= 160);
}
#[test] fn empty_text_still_renders() {
    let b = render_bubble("", &load_font(), 2);
    assert!(b.width > 0 && b.height > 0);
}
```

- [ ] **Step 3: 运行测试确认失败**

Run: `cargo test bubble::`
Expected: FAIL。

- [ ] **Step 4: 实现 `bubble.rs`**

`pub struct Bubble { width:u32, height:u32, pixels:Vec<u32> }`（预乘 ARGB）。
`load_font()->fontdue::Font`：`Font::from_bytes(include_bytes!("../assets/fonts/cjk.ttf"), FontSettings::default())`。
`render_bubble(text:&str, font:&Font, scale:u32)->Bubble`：测量字形宽度换行（最大宽 360 / scale、最大行 3），绘制圆角矩形 + 向下尾巴 + 文字（可参考 DIYPets bubble 的配色与形状，但文字用 fontdue 栅格化中文）。

- [ ] **Step 5: 运行测试确认通过**

Run: `cargo test bubble::`
Expected: PASS。

- [ ] **Step 6: 提交**

```bash
git add src/bubble.rs assets/fonts/cjk.ttf CREDITS.md
git commit -m "add CJK speech bubble renderer"
```

### Task 4: 动画与随机数

**Files:**
- Create: `src/anim.rs`

**Interfaces:**
- Consumes: 无
- Produces: `anim::{Rng, next_idle_interval, clamp_scales}`（Task 6/7 使用）

- [ ] **Step 1: 写失败测试**

```rust
#[test] fn rng_deterministic_and_interval_in_range() {
    let mut a = Rng::new(42); let mut b = Rng::new(42);
    assert_eq!(a.next_u32(), b.next_u32());
    for _ in 0..100 {
        let t = next_idle_interval(&mut a);
        assert!((4.0..=12.0).contains(&t));
    }
}
#[test] fn clamp_scales_bounds() {
    assert_eq!(clamp_scales(0.0, 99.0), (0.75, 1.30));
    assert_eq!(clamp_scales(1.0, 1.0), (1.0, 1.0));
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test anim::`
Expected: FAIL。

- [ ] **Step 3: 实现 `anim.rs`**

`pub struct Rng { state:u64 }`（xorshift64*）：`new(seed)`、`next_u32()`、`next_f32()->f32`。
`next_idle_interval(rng:&mut Rng)->f32`：`4.0 + rng.next_f32()*8.0`。
`clamp_scales(sx:f32, sy:f32)->(f32,f32)`：各自 clamp 到 `0.75..=1.30`。

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test anim::`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add src/anim.rs
git commit -m "add idle timing rng and scale clamping"
```

### Task 5: 帧合成

**Files:**
- Create: `src/frame.rs`

**Interfaces:**
- Consumes: `sprite::Sprite`、`bubble::Bubble`、`vendor::squash::apply_squash_nearest`、`anim::clamp_scales`
- Produces: `frame::{Frame, compose_frame}`（Task 7 使用）

- [ ] **Step 1: 写失败测试**

```rust
#[test] fn no_bubble_passthrough_and_with_bubble_taller() {
    let s = Sprite { width: 8, height: 8, pixels: vec![0xFF_0000_00; 64] };
    let f = compose_frame(&s, None, 1.0, 1.0);
    assert_eq!((f.width, f.height), (8, 8));
    assert_eq!(f.pixels, s.pixels);
    let b = Bubble { width: 6, height: 4, pixels: vec![0xFF_FFFF_FF; 24] };
    let f2 = compose_frame(&s, Some(&b), 1.0, 1.0);
    assert_eq!((f2.width, f2.height), (8, 12));
}
#[test] fn degenerate_scale_is_clamped_not_panic() {
    let s = Sprite { width: 8, height: 8, pixels: vec![0; 64] };
    let f = compose_frame(&s, None, 0.0, 100.0);
    assert_eq!((f.width, f.height), (8, 8));
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test frame::`
Expected: FAIL。

- [ ] **Step 3: 实现 `frame.rs`**

`pub struct Frame { width:u32, height:u32, pixels:Vec<u32> }`。
`compose_frame(sprite:&Sprite, bubble:Option<&Bubble>, scale_x:f32, scale_y:f32)->Frame`：先用 `clamp_scales`，`width = max(sprite.width, bubble.width)`、`height = sprite.height + bubble.height（可选）`；把 `apply_squash_nearest` 结果按「脚部锚定」放到帧底部居中，再把气泡 alpha-over 到精灵上方居中。

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test frame::`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add src/frame.rs
git commit -m "add frame compositor over squashed sprite"
```

### Task 6: 宠物状态机

**Files:**
- Create: `src/pet.rs`

**Interfaces:**
- Consumes: `geom::Rect`、`config::{Config, Corner}`、`anim::Rng`、`vendor::squash::SquashSpring`
- Produces: `pet::{State, Pet, PetFrameParams, new_pet, corner_anchor, snap_target, is_click, CLICK_DRAG_THRESHOLD_PX, BUBBLE_SECS}`（Task 7 使用）

- [ ] **Step 1: 写失败测试**

```rust
#[test] fn click_vs_drag_threshold() {
    assert!(is_click(3.0)); assert!(!is_click(10.0));
}
#[test] fn click_shows_line_then_hides() {
    let mut p = new_pet(Corner::BottomRight, Rect { x:0,y:0,w:1920,h:1080 }, (256,256));
    p.on_click(&mut Rng::new(1), &["好呀".into()]);
    assert_eq!(p.state, State::Clicked);
    assert_eq!(p.bubble_line.as_deref(), Some("好呀"));
    for _ in 0..(BUBBLE_SECS / 0.016) as usize { p.update(0.016, 0.0); }
    assert!(p.bubble_line.is_none());
}
#[test] fn drag_then_release_snaps_to_corner() {
    let work = Rect { x:0,y:0,w:1920,h:1080 };
    let mut p = new_pet(Corner::BottomRight, work, (256,256));
    p.on_drag_to((500, 400));
    assert_eq!(p.pos, (500, 400));
    p.on_release(work, true);
    assert_eq!(p.pos, corner_anchor(Corner::TopLeft, work, (256,256)));
}
#[test] fn empty_lines_fallback_to_default() {
    let mut p = new_pet(Corner::BottomRight, Rect { x:0,y:0,w:1920,h:1080 }, (256,256));
    p.on_click(&mut Rng::new(1), &[]);
    assert!(p.bubble_line.is_some());
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test pet::`
Expected: FAIL。

- [ ] **Step 3: 实现 `pet.rs`**

`pub enum State { Idle, Dragging, Clicked }`；常量 `CLICK_DRAG_THRESHOLD_PX:f32=6.0`、`BUBBLE_SECS:f32=4.0`、内置默认台词常量。
`pub struct Pet { state, pos:(i32,i32), size:(u32,u32), bubble_line:Option<String>, bubble_elapsed:f32, spring:SquashSpring }`。
`new_pet(corner, work, size)->Pet`（初始位置=corner_anchor）；`corner_anchor(corner,work,size)->(i32,i32)`；`snap_target(pos,work)->(i32,i32)`（用 `work.nearest_corner`）；`is_click(d)->bool`；`on_click(&mut self, rng, lines)`（lines 空则用内置默认；随机取一句；`spring.trigger_hop()`）；`on_drag_to`；`on_release(work, snap)`；`update(dt,time)->PetFrameParams`（推进 `spring.step`，空闲时 is_idle=true；点击态计时，超 `BUBBLE_SECS` 清气泡并回 Idle）。`PetFrameParams { scales:(f32,f32), bubble:Option<String> }`。

- [ ] **Step 4: 运行测试确认通过**

Run: `cargo test pet::`
Expected: PASS。

- [ ] **Step 5: 提交**

```bash
git add src/pet.rs
git commit -m "add platform-independent pet state machine"
```

### Task 7: 全屏判定 + Win32 窗口层 + 入口

**Files:**
- Create: `src/fullscreen.rs`、`src/window.rs`、`src/main.rs`

**Interfaces:**
- Consumes: 以上全部模块
- Produces: 可执行程序 `qingge-pet`；非 Windows 下 `--selfcheck` 可验证精灵与气泡管线

- [ ] **Step 1: 写失败测试（fullscreen 纯判定）**

```rust
// fullscreen.rs
#[test] fn covering_fullscreen_only_when_equal() {
    let mon = Rect { left:0, top:0, right:1920, bottom:1080 };
    assert!(is_covering_fullscreen(mon, mon));
    assert!(!is_covering_fullscreen(Rect { left:100, top:100, right:1000, bottom:800 }, mon));
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test fullscreen::`
Expected: FAIL。

- [ ] **Step 3: 实现 `fullscreen.rs`、`window.rs`、`main.rs`**

`fullscreen.rs`：`pub struct Rect { left:i32, top:i32, right:i32, bottom:i32 }` 与 `is_covering_fullscreen(win,mon)->bool`（win 完全覆盖 mon）。
`window.rs`（`#[cfg(windows)]`）：`pub fn run(cfg:Config)->!`——`windows` crate 建 `WS_EX_LAYERED|WS_EX_TOPMOST|WS_EX_TOOLWINDOW` 窗口；`WM_LBUTTONDOWN/UP/MOUSEMOVE` 判定点击/拖拽并喂给 `Pet`；`WM_RBUTTONUP` 弹菜单（退出/切换角落/大小 1x..4x，改动写回配置）；`SetTimer` 约 60fps 循环：`pet.update` → `compose_frame` → 预乘位图 `UpdateLayeredWindow`；每帧用 `fullscreen::is_covering_fullscreen` 在前台窗口覆盖显示器时隐藏；菜单「退出」`PostQuitMessage`。
`main.rs`：加载配置 → `build_sprite(include_bytes!("../知更鸟·晴歌.png"), SPRITE_GRID, MAX_COLORS)` → `scale_nearest(sprite, cfg.scale)`；`#[cfg(windows)]` 调用 `window::run(cfg)`；否则 `--selfcheck`：打印精灵尺寸、逐句渲染气泡尺寸后退出码 0（无参数则打印提示并退出码 2）。

- [ ] **Step 4: Linux 上验证**

Run: `cargo test`（全绿）；`cargo run -- --selfcheck`
Expected: 全部测试 PASS；selfcheck 打印精灵与 4 句气泡尺寸并 exit 0。

- [ ] **Step 5: 提交**

```bash
git add src/fullscreen.rs src/window.rs src/main.rs
git commit -m "add win32 layered window, fullscreen predicate, and entry point"
```

### Task 8: 交叉编译 + 打包 + 文档

**Files:**
- Create: `README.md`；更新 `CREDITS.md`

**Interfaces:**
- Consumes: 全部
- Produces: Windows x64 单 exe + 使用说明

- [ ] **Step 1: 安装交叉编译工具链（需 escalation + 网络）**

Run: `rustup target add x86_64-pc-windows-gnu`；安装 mingw-w64（Debian/Ubuntu：`sudo apt-get install -y gcc-mingw-w64-x86-64`）。
Expected: `rustup target list --installed` 含 `x86_64-pc-windows-gnu`；`x86_64-w64-mingw32-gcc --version` 可用。

- [ ] **Step 2: 构建 Windows exe**

Run: `cargo build --release --target x86_64-pc-windows-gnu`
Expected: 生成 `target/x86_64-pc-windows-gnu/release/qingge-pet.exe`。

- [ ] **Step 3: 写 README 与 CREDITS**

README 写：下载/运行方式（双击 exe）、退出（右击宠物 → 退出）、配置说明（`%APPDATA%\qingge-pet\config.toml` 可改大小/角落/台词）、开发命令。CREDITS 补齐 DIYPets 与字体归属。

- [ ] **Step 4: 验证并提交**

Run: `ls -lh target/x86_64-pc-windows-gnu/release/qingge-pet.exe`；`cargo test` 仍全绿。
Expected: exe 存在且大小合理（远小于 Electron 产物）；测试全绿。

```bash
git add README.md CREDITS.md
git commit -m "add cross-compile target, packaging docs, and credits"
```

---

## Self-Review 备注

- 覆盖核对：设计文档的目标/非目标/反目标均映射到 Task 1–8；「像素化、角落待机、点击回应、拖拽、全屏隐藏、TOML 配置、轻量、交叉编译交付」均有对应任务与测试/验收。
- 类型一致性：`Sprite/Bubble/Frame/PetFrameParams/Config/Corner/Rect` 各任务的 Interfaces 块定义唯一，后续任务引用同名同型。
- Review Focus 五条均已落到对应任务的测试步骤。
- 执行注意事项：`.git` 在沙箱只读，所有 `git add/commit` 需 escalation；安装 Rust/mingw 需要网络与 escalation。
