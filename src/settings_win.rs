#![cfg(windows)]
#![allow(static_mut_refs)]

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, DeleteObject, EndPaint, GetTextExtentPoint32W, HDC, HFONT, HGDIOBJ,
    InvalidateRect, SelectObject, SetBkMode, SetDIBitsToDevice, SetTextColor, TextOutW, BITMAPINFO,
    BITMAPINFOHEADER, DIB_RGB_COLORS, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, GetWindowRect, GetWindowTextW,
    PostQuitMessage, RegisterClassW, SetForegroundWindow, SetWindowPos, SetWindowTextW, ShowWindow,
    CS_HREDRAW, CS_VREDRAW, SWP_NOSIZE, SWP_NOZORDER, SW_SHOW, WM_DESTROY, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WINDOW_STYLE, WNDCLASSW, WS_BORDER, WS_CHILD,
    WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

use crate::config::{Config, Corner};
use crate::geom::Rect;

const PANEL_W: i32 = 360;
const PANEL_H: i32 = 540;

const BG: u32 = 0xFF_F4_FA_FF;
const BORDER: u32 = 0xFF_9E_C2_E4;
const BUTTON: u32 = 0xFF_E4_F1_FC;
const BUTTON_ACTIVE: u32 = 0xFF_B8_D8_F4;
const BUTTON_EDGE: u32 = 0xFF_7F_A8_D0;
const TEXT_RGB: u32 = 0x0033_3A_44;
const TEXT_ON_BUTTON_RGB: u32 = 0x002B_4A_6B;
const ES_AUTOHSCROLL: WINDOW_STYLE = WINDOW_STYLE(0x0080);

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

fn hit(x: i32, y: i32, r: Rect) -> bool {
    x >= r.x && x < r.right() && y >= r.y && y < r.bottom()
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn utf16z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct SettingsState {
    hwnd: HWND,
    cfg: Config,
    edit: HWND,
    text_font: HFONT,
    dragging_window: bool,
    drag_anchor: (i32, i32),
    slider_drag: bool,
}

static mut SETTINGS: Option<SettingsState> = None;

struct Layout {
    close: Rect,
    minus: Rect,
    plus: Rect,
    slider: Rect,
    autostart: Rect,
    corners: [Rect; 4],
    remember: Rect,
    snap: Rect,
    add: Rect,
    remove: Rect,
    reset: Rect,
    exit: Rect,
    close_panel: Rect,
}

fn layout() -> Layout {
    Layout {
        close: rect(PANEL_W - 28, 0, 28, 28),
        minus: rect(12, 50, 48, 28),
        plus: rect(70, 50, 48, 28),
        slider: rect(12, 100, 200, 18),
        autostart: rect(220, 140, 64, 24),
        corners: [
            rect(12, 206, 74, 28),
            rect(94, 206, 74, 28),
            rect(176, 206, 74, 28),
            rect(258, 206, 74, 28),
        ],
        remember: rect(12, 244, 140, 28),
        snap: rect(160, 244, 140, 28),
        add: rect(260, 308, 88, 26),
        remove: rect(260, 340, 88, 26),
        reset: rect(260, 372, 88, 26),
        exit: rect(12, PANEL_H - 36, 150, 28),
        close_panel: rect(170, PANEL_H - 36, 150, 28),
    }
}

fn fill_rect(buf: &mut [u32], r: Rect, color: u32) {
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            if x >= 0 && x < PANEL_W && y >= 0 && y < PANEL_H {
                buf[(y * PANEL_W + x) as usize] = color;
            }
        }
    }
}

fn draw_button(buf: &mut [u32], r: Rect, active: bool) {
    fill_rect(buf, r, BUTTON_EDGE);
    fill_rect(
        buf,
        rect(r.x + 2, r.y + 2, r.w - 4, r.h - 4),
        if active { BUTTON_ACTIVE } else { BUTTON },
    );
}

fn draw_toggle(buf: &mut [u32], r: Rect, on: bool) {
    fill_rect(buf, r, BUTTON_EDGE);
    fill_rect(
        buf,
        rect(r.x + 2, r.y + 2, r.w - 4, r.h - 4),
        if on { BUTTON_ACTIVE } else { BUTTON },
    );
    let knob_w = r.w / 2;
    let knob = if on {
        rect(r.x + r.w - knob_w, r.y, knob_w, r.h)
    } else {
        rect(r.x, r.y, knob_w, r.h)
    };
    fill_rect(buf, knob, BUTTON_ACTIVE);
}

fn render_panel() -> Vec<u32> {
    let mut buf = vec![BG; (PANEL_W * PANEL_H) as usize];
    let lay = layout();
    let cfg = &unsafe { SETTINGS.as_ref().expect("settings not initialized") }.cfg;

    fill_rect(&mut buf, rect(0, 0, PANEL_W, 2), BORDER);
    fill_rect(&mut buf, rect(0, PANEL_H - 2, PANEL_W, 2), BORDER);
    fill_rect(&mut buf, rect(0, 0, 2, PANEL_H), BORDER);
    fill_rect(&mut buf, rect(PANEL_W - 2, 0, 2, PANEL_H), BORDER);

    draw_button(&mut buf, lay.minus, false);
    draw_button(&mut buf, lay.plus, false);

    let slider_frac = (cfg.anim_strength / 2.0).clamp(0.0, 1.0);
    let handle_x = lay.slider.x + ((lay.slider.w - 12) as f32 * slider_frac) as i32;
    fill_rect(&mut buf, lay.slider, BUTTON_EDGE);
    fill_rect(
        &mut buf,
        rect(lay.slider.x + 2, lay.slider.y + 2, lay.slider.w - 4, lay.slider.h - 4),
        BUTTON,
    );
    fill_rect(&mut buf, rect(handle_x, lay.slider.y, 12, lay.slider.h), BUTTON_ACTIVE);

    draw_toggle(&mut buf, lay.autostart, cfg.auto_start);

    let corner_values = [
        Corner::BottomRight,
        Corner::BottomLeft,
        Corner::TopRight,
        Corner::TopLeft,
    ];
    for i in 0..4 {
        draw_button(
            &mut buf,
            lay.corners[i],
            cfg.pos.is_none() && cfg.corner == corner_values[i],
        );
    }
    draw_button(&mut buf, lay.remember, false);
    draw_toggle(&mut buf, lay.snap, cfg.snap_to_corner);

    draw_button(&mut buf, lay.add, false);
    draw_button(&mut buf, lay.remove, false);
    draw_button(&mut buf, lay.reset, false);
    draw_button(&mut buf, lay.exit, false);
    draw_button(&mut buf, lay.close_panel, false);

    buf
}

unsafe fn text_size(hdc: HDC, s: &str) -> (i32, i32) {
    let ws = utf16(s);
    let mut sz = SIZE::default();
    let _ = GetTextExtentPoint32W(hdc, &ws, &mut sz);
    (sz.cx, sz.cy)
}

unsafe fn out_text(hdc: HDC, x: i32, y: i32, s: &str, color: u32) {
    let _ = SetTextColor(hdc, COLORREF(color));
    let ws = utf16(s);
    let _ = TextOutW(hdc, x, y, &ws);
}

unsafe fn out_text_centered(hdc: HDC, r: Rect, s: &str, color: u32) {
    let (w, h) = text_size(hdc, s);
    out_text(hdc, r.x + (r.w - w) / 2, r.y + (r.h - h) / 2, s, color);
}

unsafe fn handle_click(hwnd: HWND, x: i32, y: i32) {
    let lay = layout();
    if hit(x, y, lay.close) {
        let _ = DestroyWindow(hwnd);
        SETTINGS = None;
        return;
    }
    if hit(x, y, lay.exit) {
        let _ = DestroyWindow(hwnd);
        PostQuitMessage(0);
        return;
    }
    if hit(x, y, lay.close_panel) {
        let _ = DestroyWindow(hwnd);
        SETTINGS = None;
        return;
    }

    let mut changed = false;
    let state = SETTINGS.as_mut().expect("settings not initialized");
    if hit(x, y, lay.minus) {
        state.cfg.scale = crate::settings::prev_scale(state.cfg.scale);
        changed = true;
    } else if hit(x, y, lay.plus) {
        state.cfg.scale = crate::settings::next_scale(state.cfg.scale);
        changed = true;
    } else if hit(x, y, lay.autostart) {
        let next = !state.cfg.auto_start;
        if crate::autostart::set_auto_start(next).is_ok() {
            state.cfg.auto_start = next;
            changed = true;
        }
    } else if hit(x, y, lay.snap) {
        state.cfg.snap_to_corner = !state.cfg.snap_to_corner;
        changed = true;
    } else if hit(x, y, lay.remember) {
        state.cfg.pos = Some(crate::window::pet_position());
        changed = true;
    } else if hit(x, y, lay.add) {
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(state.edit, &mut buf);
        let text = String::from_utf16_lossy(&buf[..len as usize]);
        crate::settings::add_line(&mut state.cfg.lines, &text);
        let _ = SetWindowTextW(state.edit, w!(""));
        changed = true;
    } else if hit(x, y, lay.remove) {
        if !state.cfg.lines.is_empty() {
            let i = state.cfg.lines.len() - 1;
            crate::settings::remove_line(&mut state.cfg.lines, i);
        }
        changed = true;
    } else if hit(x, y, lay.reset) {
        state.cfg.lines = crate::settings::default_lines();
        changed = true;
    } else {
        let corner_values = [
            Corner::BottomRight,
            Corner::BottomLeft,
            Corner::TopRight,
            Corner::TopLeft,
        ];
        for i in 0..4 {
            if hit(x, y, lay.corners[i]) {
                state.cfg.corner = corner_values[i];
                state.cfg.pos = None;
                changed = true;
                break;
            }
        }
    }

    if changed {
        crate::window::update_config(state.cfg.clone());
        let _ = InvalidateRect(hwnd, None, true);
    }
}

unsafe fn slider_update(hwnd: HWND, x: i32) {
    let lay = layout();
    let state = SETTINGS.as_mut().expect("settings not initialized");
    let v = crate::settings::slider_value(x, lay.slider);
    state.cfg.anim_strength = v;
    crate::window::update_config(state.cfg.clone());
    let _ = InvalidateRect(hwnd, None, true);
}

unsafe extern "system" fn settings_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    _lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint(hwnd, hdc);
            let _ = EndPaint(hwnd, &ps);
        }
        WM_LBUTTONDOWN => {
            let x = (_lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((_lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let lay = layout();
            let state = SETTINGS.as_mut().expect("settings not initialized");
            if hit(x, y, lay.slider) {
                state.slider_drag = true;
                let _ = SetCapture(hwnd);
                slider_update(hwnd, x);
            } else if y < 28 && !hit(x, y, lay.close) {
                state.dragging_window = true;
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor).is_ok() {
                    let mut wr = RECT::default();
                    if GetWindowRect(hwnd, &mut wr).is_ok() {
                        state.drag_anchor = (cursor.x - wr.left, cursor.y - wr.top);
                    }
                }
                let _ = SetCapture(hwnd);
            } else {
                handle_click(hwnd, x, y);
            }
        }
        WM_MOUSEMOVE => {
            let state = SETTINGS.as_mut().expect("settings not initialized");
            if state.slider_drag {
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor).is_ok() {
                    let mut wr = RECT::default();
                    if GetWindowRect(hwnd, &mut wr).is_ok() {
                        slider_update(hwnd, cursor.x - wr.left);
                    }
                }
            } else if state.dragging_window {
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor).is_ok() {
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        cursor.x - state.drag_anchor.0,
                        cursor.y - state.drag_anchor.1,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER,
                    );
                }
            }
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            let state = SETTINGS.as_mut().expect("settings not initialized");
            state.slider_drag = false;
            state.dragging_window = false;
        }
        WM_DESTROY => {
            if let Some(state) = SETTINGS.take() {
                let _ = DeleteObject(HGDIOBJ(state.text_font.0));
            }
        }
        _ => return DefWindowProcW(hwnd, msg, wparam, _lparam),
    }
    LRESULT(0)
}

unsafe fn paint(_hwnd: HWND, hdc: HDC) {
    let buf = render_panel();
    let header = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: PANEL_W,
        biHeight: -PANEL_H,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: 0,
        biSizeImage: 0,
        biXPelsPerMeter: 0,
        biYPelsPerMeter: 0,
        biClrUsed: 0,
        biClrImportant: 0,
    };
    let info = BITMAPINFO {
        bmiHeader: header,
        bmiColors: [Default::default(); 1],
    };
    let _ = SetDIBitsToDevice(
        hdc,
        0,
        0,
        PANEL_W as u32,
        PANEL_H as u32,
        0,
        0,
        0,
        PANEL_H as u32,
        buf.as_ptr() as *const core::ffi::c_void,
        &info,
        DIB_RGB_COLORS,
    );

    let lay = layout();
    let state = SETTINGS.as_ref().expect("settings not initialized");
    let cfg = &state.cfg;
    let _ = SelectObject(hdc, HGDIOBJ(state.text_font.0));
    let _ = SetBkMode(hdc, TRANSPARENT);

    out_text(hdc, 12, 6, "晴歌 · 设置", TEXT_RGB);
    out_text(hdc, 10, 28, "大小", TEXT_RGB);
    out_text(hdc, 132, 56, &format!("{}x", cfg.scale), TEXT_RGB);
    out_text(hdc, 10, 78, "动画强度", TEXT_RGB);
    out_text(hdc, 220, 100, &format!("{:.1}", cfg.anim_strength), TEXT_RGB);
    out_text(hdc, 10, 146, "开机自启", TEXT_RGB);
    out_text_centered(
        hdc,
        lay.autostart,
        if cfg.auto_start { "开" } else { "关" },
        TEXT_ON_BUTTON_RGB,
    );
    out_text(hdc, 10, 186, "位置", TEXT_RGB);

    let corner_labels = ["右下", "左下", "右上", "左上"];
    for i in 0..4 {
        out_text_centered(hdc, lay.corners[i], corner_labels[i], TEXT_ON_BUTTON_RGB);
    }
    out_text_centered(hdc, lay.remember, "记住当前位置", TEXT_ON_BUTTON_RGB);
    out_text(hdc, 160, 226, "松手吸回", TEXT_RGB);
    out_text_centered(
        hdc,
        lay.snap,
        if cfg.snap_to_corner { "开" } else { "关" },
        TEXT_ON_BUTTON_RGB,
    );

    out_text(hdc, 10, 286, "台词", TEXT_RGB);
    for (i, line) in cfg.lines.iter().take(3).enumerate() {
        let label = if line.chars().count() > 16 {
            let cut: String = line.chars().take(16).collect();
            format!("{cut}…")
        } else {
            line.clone()
        };
        out_text(hdc, 14, 342 + (i as i32) * 20, &label, TEXT_RGB);
    }

    out_text_centered(hdc, lay.add, "添加", TEXT_ON_BUTTON_RGB);
    out_text_centered(hdc, lay.remove, "删除", TEXT_ON_BUTTON_RGB);
    out_text_centered(hdc, lay.reset, "恢复默认", TEXT_ON_BUTTON_RGB);
    out_text_centered(hdc, lay.exit, "退出程序", TEXT_ON_BUTTON_RGB);
    out_text_centered(hdc, lay.close_panel, "关闭面板", TEXT_ON_BUTTON_RGB);
    out_text_centered(hdc, lay.close, "X", TEXT_RGB);
}

pub fn show(cfg: Config) {
    unsafe {
        if let Some(state) = SETTINGS.as_mut() {
            state.cfg = cfg;
            let _ = InvalidateRect(state.hwnd, None, true);
            let _ = SetForegroundWindow(state.hwnd);
            return;
        }

        let module = GetModuleHandleW(None).expect("GetModuleHandleW failed");
        let instance = HINSTANCE(module.0);
        let class_name = utf16z("QinggePetSettingsWindow");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(settings_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: Default::default(),
            hCursor: Default::default(),
            hbrBackground: Default::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
        };
        let _ = RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST,
            PCWSTR(class_name.as_ptr()),
            w!("晴歌 · 设置"),
            WS_POPUP,
            100,
            100,
            PANEL_W,
            PANEL_H,
            None,
            None,
            instance,
            None,
        )
        .expect("CreateWindowExW failed");

        let edit = CreateWindowExW(
            Default::default(),
            w!("EDIT"),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | ES_AUTOHSCROLL,
            12,
            308,
            240,
            26,
            hwnd,
            None,
            instance,
            None,
        )
        .expect("CreateWindowExW edit failed");

        let face = utf16z("Microsoft YaHei UI");
        let text_font = CreateFontW(
            -16, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, PCWSTR(face.as_ptr()),
        );

        SETTINGS = Some(SettingsState {
            hwnd,
            cfg,
            edit,
            text_font,
            dragging_window: false,
            drag_anchor: (0, 0),
            slider_drag: false,
        });

        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
}
