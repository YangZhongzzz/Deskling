# Deskling

一只住在 Windows 桌面角落的像素风桌宠。当前内置形象为「知更鸟·晴歌」，安静待机、偶尔轻轻动一下；点击会弹跳并冒出一句台词；可以拖到任意位置。产品正朝着维护多只桌宠的方向演进。

## 运行

下载 `deskling.exe`，双击运行。桌面上会出现晴歌，默认停在屏幕右下角（避开任务栏）。

- 左键单击：轻跳 + 说话气泡。
- 左键双击：开心转圈（伴随星光与音符特效）。
- 左键连续快戳（5 次以上）：触发晕乎乎晃动与小星星特效。
- 鼠标悬停与来回轻滑：轻微好奇歪头，反复抚摸会触发「摸摸头」蹭蹭并飘出像素爱心。
- 左键按住拖动：拎起时随移动速度自然摆动；松手后平滑滑回最近的角落；拖动时快速左右摇晃会让桌宠头晕。
- 鼠标滚轮：向上滚动触发「开心高跳」，向下滚动触发「缩成一团」。
- 鼠标中键点击：表演「唱歌跳舞」并飘出像素音符。
- 待机与打盹：闲置时会自主歪头、左右张望、伸懒腰或轻哼小曲；长时间无互动会自动打盹并飘出 `Zzz`，点击即可叫醒。
- 鼠标移到桌宠上：鼠标指针会变成一只小鸟样式。
- 右键点击：弹出菜单（互动动作子菜单 / 切换角落 / 切换大小 / 设置 / 退出）。
- 全屏游戏或视频时自动隐藏，退出全屏后恢复。

## 配置

首次运行后，配置文件位于 `%APPDATA%\Deskling\config.toml`，可修改：

```toml
[app]
auto_start = false # 是否开机自启

[[pets]]
id = "qingge"
name = "晴歌"
sprite = "qingge"
scale = 2          # 1..4 的整数倍缩放
corner = "bottom_right"
lines = ["我在呢", "♪", "怎么了？", "歇一歇吧"]
anim_strength = 1.0
snap_to_corner = true
hide_on_fullscreen = true
idle_actions = true
pos = [100, 200]   # 可选：固定位置（屏幕坐标）；删除该行则按 corner 停靠角落
```

修改后重启程序生效。也可以右键宠物 →「设置」，在设置面板里修改桌宠昵称、大小、动画强度、停靠位置、全屏自动隐藏与台词（支持点击「试说」即时预览气泡），也可以切换程序的开机自启，改动即时保存。

## 构建

本机（Linux）交叉编译 Windows 版本：

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt-get install -y gcc-mingw-w64-x86-64
cargo build --release --target x86_64-pc-windows-gnu
```

产物在 `target/x86_64-pc-windows-gnu/release/deskling.exe`。

逻辑自检（无需 Windows）：

```bash
cargo run --release -- --selfcheck
```

## 许可与致谢

- 像素化与呼吸挤压算法来自 [DIYPets](https://github.com/smresponsibilities/diypets)（MIT / Apache-2.0），详见 `CREDITS.md`。
- 内置字体为 Noto Sans CJK SC 子集（SIL OFL 1.1），详见 `CREDITS.md`。
