#![cfg(windows)]
#![allow(static_mut_refs)]

use std::ptr::null_mut;
use std::time::Instant;

use fontdue::Font;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    BOOL, COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC,
    GetMonitorInfoW, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    AC_SRC_ALPHA, DIB_RGB_COLORS, HDC, HGDIOBJ, HMONITOR, MONITORINFO,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_HOVER, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindowRect, KillTimer,
    PostQuitMessage, RegisterClassW, SetTimer, ShowWindow, SystemParametersInfoW, TrackPopupMenu,
    TranslateMessage, UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, MF_STRING, MSG, SM_CXSCREEN,
    SM_CYSCREEN, SPI_GETWORKAREA, SW_HIDE, SW_SHOWNA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    TPM_NONOTIFY, TPM_RIGHTBUTTON, ULW_ALPHA, WM_COMMAND, WM_DESTROY, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::anim::{next_idle_interval, Rng};
use crate::bubble;
use crate::config::Config;
use crate::frame::{compose_frame, sprite_x_offset, sprite_y_offset, Frame};
use crate::fullscreen::is_covering_fullscreen;
use crate::geom::Rect;
use crate::hover::{build_glow_layer, scale_glow, GlowLayer, HOVER_PAD};
use crate::pet::{corner_anchor, is_click, new_pet, release_pos, resolve_start_pos, Pet, State};
use crate::sprite::{scale_nearest, Sprite};

const ID_CYCLE_CORNER: usize = 1;
const ID_CYCLE_SIZE: usize = 2;
const ID_QUIT: usize = 3;
const ID_SETTINGS: usize = 4;

const WM_MOUSEHOVER: u32 = 0x02A1;
const WM_MOUSELEAVE: u32 = 0x02A3;
const HOVER_DEFAULT: u32 = 0xFFFF_FFFF;

struct App {
    cfg: Config,
    font: Font,
    base_sprite: Sprite,
    display_sprite: Sprite,
    base_glow: GlowLayer,
    display_glow: GlowLayer,
    pet: Pet,
    rng: Rng,
    work: Rect,
    dragging: bool,
    drag_offset: (i32, i32),
    press_pos: (i32, i32),
    start: Instant,
    last_tick: Instant,
    idle_timer: f32,
    idle_interval: f32,
    hidden: bool,
    hovered: bool,
}

static mut APP: Option<App> = None;

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn render(hwnd: HWND) {
    let app = APP.as_mut().expect("app not initialized");
    let now = Instant::now();
    let dt = now.duration_since(app.last_tick).as_secs_f32().min(0.05);
    app.last_tick = now;
    let time = now.duration_since(app.start).as_secs_f32();

    let params = app.pet.update(dt, time);
    if app.pet.state == State::Idle {
        app.idle_timer += dt;
        if app.idle_timer >= app.idle_interval {
            app.pet.spring.trigger_land();
            app.idle_timer = 0.0;
            app.idle_interval = next_idle_interval(&mut app.rng);
        }
    }
    let bubble = params
        .bubble
        .as_deref()
        .map(|line| bubble::render_bubble(line, &app.font, app.cfg.scale));
    let pad = HOVER_PAD * app.cfg.scale;
    let glow = if app.hovered {
        Some(&app.display_glow)
    } else {
        None
    };
    let frame = compose_frame(
        &app.display_sprite,
        bubble.as_ref(),
        glow,
        pad,
        params.scales.0,
        params.scales.1,
    );

    let (pet_x, pet_y) = app.pet.pos;
    let bubble_h = bubble.as_ref().map(|b| b.height).unwrap_or(0);
    let win_x = pet_x - sprite_x_offset(frame.width, app.display_sprite.width) as i32;
    let win_y = pet_y - sprite_y_offset(bubble_h, pad) as i32;

    let should_hide = if app.cfg.hide_on_fullscreen {
        let mon = Rect {
            x: 0,
            y: 0,
            w: GetSystemMetrics(SM_CXSCREEN),
            h: GetSystemMetrics(SM_CYSCREEN),
        };
        let mut wr = RECT::default();
        if GetWindowRect(GetForegroundWindow(), &mut wr).is_ok() {
            let win = Rect {
                x: wr.left,
                y: wr.top,
                w: wr.right - wr.left,
                h: wr.bottom - wr.top,
            };
            is_covering_fullscreen(win, mon)
        } else {
            false
        }
    } else {
        false
    };
    if should_hide != app.hidden {
        let _ = ShowWindow(hwnd, if should_hide { SW_HIDE } else { SW_SHOWNA });
        app.hidden = should_hide;
    }
    if should_hide {
        return;
    }

    blit(hwnd, &frame, win_x, win_y);
}

unsafe fn blit(hwnd: HWND, frame: &Frame, x: i32, y: i32) {
    let screen_dc = GetDC(None);
    let mem_dc = CreateCompatibleDC(screen_dc);

    let header = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: frame.width as i32,
        biHeight: -(frame.height as i32),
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

    let mut bits: *mut core::ffi::c_void = null_mut();
    let hbmp = CreateDIBSection(
        mem_dc,
        &info,
        DIB_RGB_COLORS,
        &mut bits,
        HANDLE::default(),
        0,
    )
    .expect("CreateDIBSection failed");
    std::ptr::copy_nonoverlapping(
        frame.pixels.as_ptr(),
        bits as *mut u32,
        frame.pixels.len(),
    );

    let old: HGDIOBJ = SelectObject(mem_dc, HGDIOBJ(hbmp.0));
    let pt_dst = POINT { x, y };
    let size = SIZE {
        cx: frame.width as i32,
        cy: frame.height as i32,
    };
    let pt_src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: 0, // AC_SRC_OVER
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let _ = UpdateLayeredWindow(
        hwnd,
        screen_dc,
        Some(&pt_dst as *const POINT),
        Some(&size as *const SIZE),
        mem_dc,
        Some(&pt_src as *const POINT),
        COLORREF(0),
        Some(&blend as *const BLENDFUNCTION),
        ULW_ALPHA,
    );

    SelectObject(mem_dc, old);
    let _ = DeleteObject(HGDIOBJ(hbmp.0));
    let _ = DeleteDC(mem_dc);
    let _ = ReleaseDC(None, screen_dc);
}

unsafe fn show_menu(hwnd: HWND) {
    let menu = CreatePopupMenu().expect("CreatePopupMenu failed");
    let labels = [
        (ID_CYCLE_CORNER, "切换角落"),
        (ID_CYCLE_SIZE, "切换大小"),
        (ID_SETTINGS, "设置"),
        (ID_QUIT, "退出"),
    ];
    for (id, label) in labels {
        let v = utf16(label);
        let _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(v.as_ptr()));
    }
    let mut cursor = POINT::default();
    if GetCursorPos(&mut cursor).is_ok() {
        let _ = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_NONOTIFY,
            cursor.x,
            cursor.y,
            0,
            hwnd,
            None,
        );
    }
    let _ = DestroyMenu(menu);
}

unsafe fn cycle_corner() {
    let app = APP.as_mut().expect("app not initialized");
    app.cfg.corner = app.cfg.corner.next();
    app.cfg.pos = None;
    app.pet.pos = corner_anchor(
        app.cfg.corner,
        app.work,
        (app.display_sprite.width, app.display_sprite.height),
    );
    let _ = crate::config::save_config(&app.cfg);
}

unsafe fn cycle_size() {
    let app = APP.as_mut().expect("app not initialized");
    app.cfg.scale = app.cfg.scale % 4 + 1;
    app.display_sprite = scale_nearest(&app.base_sprite, app.cfg.scale);
    app.display_glow = scale_glow(&app.base_glow, app.cfg.scale);
    app.pet.size = (app.display_sprite.width, app.display_sprite.height);
    if app.cfg.pos.is_none() {
        app.pet.pos = corner_anchor(app.cfg.corner, app.work, app.pet.size);
    }
    let _ = crate::config::save_config(&app.cfg);
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    _lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER => render(hwnd),
        WM_LBUTTONDOWN => {
            let mut cursor = POINT::default();
            if GetCursorPos(&mut cursor).is_ok() {
                let app = APP.as_mut().expect("app not initialized");
                app.press_pos = (cursor.x, cursor.y);
                app.drag_offset = (cursor.x - app.pet.pos.0, cursor.y - app.pet.pos.1);
                app.dragging = true;
                app.hovered = false;
            }
            let _ = SetCapture(hwnd);
        }
        WM_MOUSEMOVE => {
            let app = APP.as_mut().expect("app not initialized");
            if app.dragging {
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor).is_ok() {
                    app.pet.on_drag_to((
                        cursor.x - app.drag_offset.0,
                        cursor.y - app.drag_offset.1,
                    ));
                }
            } else {
                arm_track_mouse(hwnd);
            }
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            let app = APP.as_mut().expect("app not initialized");
            app.dragging = false;
            let mut cursor = POINT::default();
            if GetCursorPos(&mut cursor).is_ok() {
                let dx = (cursor.x - app.press_pos.0) as f32;
                let dy = (cursor.y - app.press_pos.1) as f32;
                let dist = (dx * dx + dy * dy).sqrt();
                if is_click(dist) {
                    let lines = app.cfg.lines.clone();
                    app.pet.on_click(&mut app.rng, &lines);
                } else {
                    let fixed = app.cfg.pos.is_some();
                    let new_pos = release_pos(
                        app.pet.pos,
                        app.pet.size,
                        app.work,
                        app.cfg.snap_to_corner,
                        fixed,
                    );
                    app.pet.pos = new_pos;
                    if fixed {
                        app.cfg.pos = Some(new_pos);
                        let _ = crate::config::save_config(&app.cfg);
                    }
                    app.pet.spring.trigger_land();
                }
            }
        }
        WM_RBUTTONUP => show_menu(hwnd),
        WM_MOUSEHOVER => {
            let app = APP.as_mut().expect("app not initialized");
            if !app.hovered && !app.dragging {
                app.hovered = true;
                app.pet.on_hover_enter();
            }
        }
        WM_MOUSELEAVE => {
            let app = APP.as_mut().expect("app not initialized");
            app.hovered = false;
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as usize;
            match id {
                ID_CYCLE_CORNER => cycle_corner(),
                ID_CYCLE_SIZE => cycle_size(),
                ID_SETTINGS => show_settings(),
                ID_QUIT => {
                    let _ = KillTimer(hwnd, 1);
                    PostQuitMessage(0);
                }
                _ => {}
            }
        }
        WM_DESTROY => {
            let _ = KillTimer(hwnd, 1);
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(hwnd, msg, wparam, _lparam),
    }
    LRESULT(0)
}

pub fn run(cfg: Config, base_sprite: Sprite, font: Font) -> ! {
    unsafe {
        let module = GetModuleHandleW(None).expect("GetModuleHandleW failed");
        let instance = HINSTANCE(module.0);
        let class_name = utf16("QinggePetWindow");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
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

        let display_sprite = scale_nearest(&base_sprite, cfg.scale);
        let base_glow = build_glow_layer(&base_sprite);
        let display_glow = scale_glow(&base_glow, cfg.scale);
        let work = work_area();
        let works = all_work_areas();
        let mut pet = new_pet(cfg.corner, work, (display_sprite.width, display_sprite.height));
        pet.pos = resolve_start_pos(&cfg, &works, pet.size);
        pet.anim_strength = cfg.anim_strength;
        let pad = HOVER_PAD * cfg.scale;

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PCWSTR(class_name.as_ptr()),
            w!("晴歌"),
            WS_POPUP,
            0,
            0,
            (display_sprite.width + 2 * pad) as i32,
            (display_sprite.height + 2 * pad) as i32,
            None,
            None,
            instance,
            None,
        )
        .expect("CreateWindowExW failed");

        let mut rng = Rng::new(0x9E37_79B9_7F4A_7C15);
        let idle_interval = next_idle_interval(&mut rng);

        APP = Some(App {
            cfg,
            font,
            base_sprite,
            display_sprite,
            base_glow,
            display_glow,
            pet,
            rng,
            work,
            dragging: false,
            drag_offset: (0, 0),
            press_pos: (0, 0),
            start: Instant::now(),
            last_tick: Instant::now(),
            idle_timer: 0.0,
            idle_interval,
            hidden: false,
            hovered: false,
        });

        let _ = SetTimer(hwnd, 1, 16, None);
        let _ = ShowWindow(hwnd, SW_SHOWNA);
        arm_track_mouse(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    std::process::exit(0)
}

unsafe fn work_area() -> Rect {
    let mut rect = RECT::default();
    if SystemParametersInfoW(
        SPI_GETWORKAREA,
        0,
        Some(&mut rect as *mut RECT as *mut core::ffi::c_void),
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
    )
    .is_ok()
    {
        Rect {
            x: rect.left,
            y: rect.top,
            w: rect.right - rect.left,
            h: rect.bottom - rect.top,
        }
    } else {
        Rect {
            x: 0,
            y: 0,
            w: GetSystemMetrics(SM_CXSCREEN),
            h: GetSystemMetrics(SM_CYSCREEN),
        }
    }
}

unsafe fn arm_track_mouse(hwnd: HWND) {
    let mut tme = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE | TME_HOVER,
        hwndTrack: hwnd,
        dwHoverTime: HOVER_DEFAULT,
    };
    let _ = TrackMouseEvent(&mut tme);
}

struct MonitorCollect {
    primary: Option<Rect>,
    others: Vec<Rect>,
}

unsafe fn all_work_areas() -> Vec<Rect> {
    unsafe extern "system" fn enum_proc(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let collect = &mut *(data.0 as *mut MonitorCollect);
        let mut info = MONITORINFO::default();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut info).as_bool() {
            let r = Rect {
                x: info.rcWork.left,
                y: info.rcWork.top,
                w: info.rcWork.right - info.rcWork.left,
                h: info.rcWork.bottom - info.rcWork.top,
            };
            if info.dwFlags & 1 != 0 {
                collect.primary = Some(r);
            } else {
                collect.others.push(r);
            }
        }
        BOOL(1)
    }

    let mut collect = MonitorCollect {
        primary: None,
        others: Vec::new(),
    };
    let _ = EnumDisplayMonitors(
        None,
        None,
        Some(enum_proc),
        LPARAM(&mut collect as *mut MonitorCollect as isize),
    );
    let mut out = Vec::with_capacity(collect.others.len() + 1);
    if let Some(p) = collect.primary {
        out.push(p);
    }
    out.extend(collect.others);
    if out.is_empty() {
        vec![work_area()]
    } else {
        out
    }
}

pub(crate) fn current_config() -> Config {
    unsafe { APP.as_ref().expect("app not initialized").cfg.clone() }
}

pub(crate) fn pet_position() -> (i32, i32) {
    unsafe { APP.as_ref().expect("app not initialized").pet.pos }
}

pub(crate) fn show_settings() {
    crate::settings_win::show(current_config());
}

pub(crate) fn update_config(new: Config) {
    unsafe {
        let app = APP.as_mut().expect("app not initialized");
        app.cfg = new;
        app.display_sprite = scale_nearest(&app.base_sprite, app.cfg.scale);
        app.display_glow = scale_glow(&app.base_glow, app.cfg.scale);
        app.pet.size = (app.display_sprite.width, app.display_sprite.height);
        let works = all_work_areas();
        app.pet.pos = resolve_start_pos(&app.cfg, &works, app.pet.size);
        app.pet.anim_strength = app.cfg.anim_strength;
        let _ = crate::config::save_config(&app.cfg);
    }
}
