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
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindowRect, KillTimer,
    PostQuitMessage, RegisterClassW, SetCursor, SetTimer, ShowWindow, SystemParametersInfoW,
    TrackPopupMenu, TranslateMessage, UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, HCURSOR,
    HTCLIENT, MF_STRING, MSG, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA, SW_HIDE, SW_SHOWNA,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, TPM_RIGHTBUTTON, ULW_ALPHA, WM_COMMAND,
    WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WM_SETCURSOR,
    WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

use crate::anim::{next_idle_interval, Rng};
use crate::bubble;
use crate::config::{AppConfig, DesklingConfig, PetConfig};
use crate::cursor::PetCursor;
use crate::frame::{compose_frame, Frame};
use crate::fullscreen::is_covering_fullscreen;
use crate::geom::Rect;
use crate::pet::{corner_anchor, is_click, new_pet, release_pos, resolve_start_pos, Pet, State};
use crate::settings::PetChange;
use crate::sprite::{scale_nearest, Sprite};

const ID_CYCLE_CORNER: usize = 1;
const ID_CYCLE_SIZE: usize = 2;
const ID_QUIT: usize = 3;
const ID_SETTINGS: usize = 4;


struct PetInstance {
    hwnd: HWND,
    cfg: PetConfig,
    base_sprite: Sprite,
    display_sprite: Sprite,
    cursor: PetCursor,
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
}

static mut INSTANCES: Vec<PetInstance> = Vec::new();
static mut APP_CONFIG: Option<AppConfig> = None;
static mut FONT: Option<Font> = None;

unsafe fn instance_index(hwnd: HWND) -> usize {
    INSTANCES
        .iter()
        .position(|i| i.hwnd == hwnd)
        .expect("instance not found")
}

unsafe fn persist_config() {
    let _ = crate::config::save_config(&current_config());
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn render(hwnd: HWND) {
    let idx = instance_index(hwnd);
    let app = &mut INSTANCES[idx];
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
        .map(|line| {
            let font = FONT.as_ref().expect("font not initialized");
            bubble::render_bubble(line, font, app.cfg.scale)
        });
    let frame = compose_frame(
        &app.display_sprite,
        bubble.as_ref(),
        params.scales.0,
        params.scales.1,
    );

    let (pet_x, pet_y) = app.pet.pos;
    let bubble_h = bubble.as_ref().map(|b| b.height).unwrap_or(0);
    let win_x = pet_x - ((frame.width - app.display_sprite.width) / 2) as i32;
    let win_y = pet_y - bubble_h as i32;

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
            TPM_RIGHTBUTTON,
            cursor.x,
            cursor.y,
            0,
            hwnd,
            None,
        );
    }
    let _ = DestroyMenu(menu);
}

unsafe fn cycle_corner(hwnd: HWND) {
    let idx = instance_index(hwnd);
    let app = &mut INSTANCES[idx];
    app.cfg.corner = app.cfg.corner.next();
    app.cfg.pos = None;
    app.pet.pos = corner_anchor(
        app.cfg.corner,
        app.work,
        (app.display_sprite.width, app.display_sprite.height),
    );
    persist_config();
    crate::settings_win::refresh_options(hwnd);
}

unsafe fn cycle_size(hwnd: HWND) {
    let idx = instance_index(hwnd);
    let app = &mut INSTANCES[idx];
    app.cfg.scale = app.cfg.scale % 4 + 1;
    app.display_sprite = scale_nearest(&app.base_sprite, app.cfg.scale);
    app.pet.size = (app.display_sprite.width, app.display_sprite.height);
    if app.cfg.pos.is_none() {
        app.pet.pos = corner_anchor(app.cfg.corner, app.work, app.pet.size);
    }
    persist_config();
    crate::settings_win::refresh_options(hwnd);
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
                let idx = instance_index(hwnd);
                let app = &mut INSTANCES[idx];
                app.press_pos = (cursor.x, cursor.y);
                app.drag_offset = (cursor.x - app.pet.pos.0, cursor.y - app.pet.pos.1);
                app.dragging = true;
            }
            let _ = SetCapture(hwnd);
        }
        WM_MOUSEMOVE => {
            let idx = instance_index(hwnd);
            let app = &mut INSTANCES[idx];
            if app.dragging {
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor).is_ok() {
                    app.pet.on_drag_to((
                        cursor.x - app.drag_offset.0,
                        cursor.y - app.drag_offset.1,
                    ));
                }
            }
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            let idx = instance_index(hwnd);
            let app = &mut INSTANCES[idx];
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
                        persist_config();
                    }
                    app.pet.spring.trigger_land();
                }
            }
        }
        WM_RBUTTONUP => show_menu(hwnd),
        WM_SETCURSOR => {
            let hit = (_lparam.0 & 0xFFFF) as u32;
            if hit == HTCLIENT {
                let idx = instance_index(hwnd);
                let cursor = HCURSOR(INSTANCES[idx].cursor.hicon.0);
                SetCursor(cursor);
                return LRESULT(1);
            }
            return DefWindowProcW(hwnd, msg, wparam, _lparam);
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as usize;
            match id {
                ID_CYCLE_CORNER => cycle_corner(hwnd),
                ID_CYCLE_SIZE => cycle_size(hwnd),
                ID_SETTINGS => crate::settings_win::show(hwnd),
                ID_QUIT => {
                    let _ = KillTimer(hwnd, 1);
                    PostQuitMessage(0);
                }
                _ => {}
            }
        }
        WM_DESTROY => {
            if let Some(idx) = INSTANCES.iter().position(|i| i.hwnd == hwnd) {
                let inst = INSTANCES.swap_remove(idx);
                inst.cursor.destroy();
            }
            let _ = KillTimer(hwnd, 1);
            if INSTANCES.is_empty() {
                PostQuitMessage(0);
            }
        }
        _ => return DefWindowProcW(hwnd, msg, wparam, _lparam),
    }
    LRESULT(0)
}

pub fn run(config: DesklingConfig, base_sprite: Sprite, font: Font) -> ! {
    unsafe {
        let module = GetModuleHandleW(None).expect("GetModuleHandleW failed");
        let instance = HINSTANCE(module.0);
        let class_name = utf16("DesklingPetWindow");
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

        FONT = Some(font);
        APP_CONFIG = Some(config.app.clone());

        for pet_cfg in &config.pets {
            let display_sprite = scale_nearest(&base_sprite, pet_cfg.scale);
            let cursor = PetCursor::new(&base_sprite);
            let work = work_area();
            let works = all_work_areas();
            let mut pet = new_pet(
                pet_cfg.corner,
                work,
                (display_sprite.width, display_sprite.height),
            );
            pet.pos = resolve_start_pos(pet_cfg, &works, pet.size);
            pet.anim_strength = pet_cfg.anim_strength;

            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                PCWSTR(class_name.as_ptr()),
                w!("Deskling"),
                WS_POPUP,
                0,
                0,
                display_sprite.width as i32,
                display_sprite.height as i32,
                None,
                None,
                instance,
                None,
            )
            .expect("CreateWindowExW failed");

            let mut rng = Rng::new(0x9E37_79B9_7F4A_7C15);
            let idle_interval = next_idle_interval(&mut rng);

            INSTANCES.push(PetInstance {
                hwnd,
                cfg: pet_cfg.clone(),
                base_sprite: base_sprite.clone(),
                display_sprite,
                cursor,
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
            });

            let _ = SetTimer(hwnd, 1, 16, None);
            let _ = ShowWindow(hwnd, SW_SHOWNA);
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if !crate::settings_win::translate_message(&msg) {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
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

pub(crate) fn current_config() -> DesklingConfig {
    unsafe {
        let app = APP_CONFIG
            .as_ref()
            .expect("app config not initialized")
            .clone();
        let pets = INSTANCES.iter().map(|i| i.cfg.clone()).collect();
        DesklingConfig { app, pets }
    }
}

pub(crate) fn pet_config(hwnd: HWND) -> Option<PetConfig> {
    unsafe { INSTANCES.iter().find(|inst| inst.hwnd == hwnd).map(|inst| inst.cfg.clone()) }
}

pub(crate) fn auto_start() -> bool {
    unsafe { APP_CONFIG.as_ref().is_some_and(|config| config.auto_start) }
}

pub(crate) fn set_auto_start(enabled: bool) -> Result<(), String> {
    let mut config = current_config();
    let previous = config.app.auto_start;
    if previous == enabled {
        return Ok(());
    }
    crate::autostart::set_auto_start(enabled)?;

    config.app.auto_start = enabled;
    if let Err(error) = crate::config::save_config(&config) {
        if let Err(rollback_error) = crate::autostart::set_auto_start(previous) {
            // The registry change took effect even though the config file could not be saved.
            unsafe { APP_CONFIG = Some(config.app) };
            return Err(format!("{error}\n无法恢复原来的开机自启设置。{rollback_error}"));
        }
        return Err(error);
    }
    unsafe { APP_CONFIG = Some(config.app) };
    Ok(())
}

pub(crate) fn update_pet(hwnd: HWND, change: PetChange) -> Result<PetConfig, String> {
    let (index, position) = unsafe {
        INSTANCES.iter().enumerate().find(|(_, inst)| inst.hwnd == hwnd)
            .map(|(index, inst)| (index, inst.pet.pos))
    }
    .ok_or_else(|| "找不到要设置的桌宠。".to_string())?;

    let mut config = current_config();
    let previous = config.pets[index].clone();
    let move_to_corner = matches!(change, PetChange::Corner(_));
    change.apply(&mut config.pets[index], position);
    let next = &config.pets[index];
    if *next != previous {
        crate::config::save_config(&config)?;
    }

    unsafe {
        let inst = &mut INSTANCES[index];
        let scale_changed = previous.scale != next.scale;
        if scale_changed {
            inst.display_sprite = scale_nearest(&inst.base_sprite, next.scale);
            inst.pet.size = (inst.display_sprite.width, inst.display_sprite.height);
        }
        if move_to_corner || (scale_changed && next.pos.is_none()) {
            inst.pet.pos = corner_anchor(next.corner, inst.work, inst.pet.size);
        }
        inst.pet.anim_strength = next.anim_strength;
        inst.cfg = next.clone();
    }
    Ok(next.clone())
}
