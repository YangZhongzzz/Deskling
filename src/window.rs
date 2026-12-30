#![cfg(windows)]

use std::ptr::null_mut;
use std::time::{Duration, Instant};

use windows::core::{PCWSTR, w};
use windows::Win32::Foundation::{
    BOOL, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, UpdateLayeredWindow, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS,
    HDC, HGDIOBJ, HBITMAP, BI_RGB, AC_SRC_ALPHA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DispatchMessageW, GetCursorPos, GetForegroundWindow, GetMessageW, GetSystemMetrics,
    GetWindowRect, KillTimer, PostQuitMessage, RegisterClassW, ReleaseCapture, SetCapture,
    SetTimer, ShowWindow, SystemParametersInfoW, TrackPopupMenu, TranslateMessage,
    UpdateLayeredWindow as _,
    WNDCLASSW, CS_HREDRAW, CS_VREDRAW, MF_STRING, MSG, SM_CXSCREEN, SM_CYSCREEN,
    SPI_GETWORKAREA, SW_HIDE, SW_SHOWNA, TPM_NONOTIFY, TPM_RIGHTBUTTON, ULW_ALPHA, WM_COMMAND,
    WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMER, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::anim::Rng;
use crate::bubble::{self, Font};
use crate::config::{Config, Corner};
use crate::frame::compose_frame;
use crate::fullscreen::is_covering_fullscreen;
use crate::geom::Rect;
use crate::pet::{is_click, new_pet, Pet};
use crate::sprite::{scale_nearest, Sprite};

const ID_CYCLE_CORNER: usize = 1;
const ID_CYCLE_SIZE: usize = 2;
const ID_QUIT: usize = 3;

struct App {
    cfg: Config,
    font: Font,
    base_sprite: Sprite,
    display_sprite: Sprite,
    pet: Pet,
    rng: Rng,
    work: Rect,
    dragging: bool,
    drag_offset: (i32, i32),
    press_pos: (i32, i32),
    last_tick: Instant,
    hidden: bool,
    hwnd: HWND,
}

static mut APP: Option<App> = None;

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wndclass_name() -> Vec<u16> {
    utf16("QinggePetWindow")
}

unsafe fn app_mut() -> &'static mut App {
    APP.as_mut().expect("app not initialized")
}

unsafe fn render(hwnd: HWND) {
    let app = APP.as_mut().expect("app not initialized");
    let now = Instant::now();
    let dt = now.duration_since(app.last_tick).as_secs_f32().min(0.05);
    app.last_tick = now;
    let time = now.elapsed().as_secs_f32();

    let params = app.pet.update(dt, time);
    let bubble = params
        .bubble
        .as_deref()
        .map(|line| bubble::render_bubble(line, &app.font, app.cfg.scale));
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

    // Fullscreen auto-hide
    let should_hide = if app.cfg.hide_on_fullscreen {
        let mon = Rect {
            x: 0,
            y: 0,
            w: GetSystemMetrics(SM_CXSCREEN),
            h: GetSystemMetrics(SM_CYSCREEN),
        };
        let mut wr = RECT::default();
        if GetWindowRect(GetForegroundWindow(), &mut wr).as_bool() {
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

unsafe fn blit(hwnd: HWND, frame: &crate::frame::Frame, x: i32, y: i32) {
    let screen_dc = GetDC(hwnd);
    let mem_dc = CreateCompatibleDC(screen_dc);

    let header = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: frame.width as i32,
        biHeight: -(frame.height as i32),
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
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
    let hbmp: HBITMAP = CreateDIBSection(mem_dc, &info, DIB_RGB_COLORS, &mut bits, None, 0)
        .expect("CreateDIBSection failed");
    std::ptr::copy_nonoverlapping(
        frame.pixels.as_ptr(),
        bits as *mut u32,
        frame.pixels.len(),
    );

    let old: HGDIOBJ = SelectObject(mem_dc, hbmp);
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
        Some(&pt_dst),
        Some(&size),
        mem_dc,
        Some(&pt_src),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );

    SelectObject(mem_dc, old);
    DeleteObject(hbmp);
    DeleteDC(mem_dc);
    ReleaseDC(hwnd, screen_dc);
}

unsafe fn show_menu(hwnd: HWND) {
    let menu = CreatePopupMenu().expect("CreatePopupMenu failed");
    let labels = [
        (ID_CYCLE_CORNER, "切换角落"),
        (ID_CYCLE_SIZE, "切换大小"),
        (ID_QUIT, "退出"),
    ];
    for (id, label) in labels {
        let v = utf16(label);
        let _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(v.as_ptr()));
    }
    let mut cursor = POINT::default();
    if GetCursorPos(&mut cursor).as_bool() {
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
    let app = app_mut();
    app.cfg.corner = app.cfg.corner.next();
    app.pet.pos = crate::pet::corner_anchor(
        app.cfg.corner,
        app.work,
        (app.display_sprite.width, app.display_sprite.height),
    );
    let _ = crate::config::save_config(&app.cfg);
}

unsafe fn cycle_size() {
    let app = app_mut();
    app.cfg.scale = app.cfg.scale % 4 + 1;
    app.display_sprite = scale_nearest(&app.base_sprite, app.cfg.scale);
    app.pet.size = (app.display_sprite.width, app.display_sprite.height);
    app.pet.pos = crate::pet::corner_anchor(app.cfg.corner, app.work, app.pet.size);
    let _ = crate::config::save_config(&app.cfg);
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER => render(hwnd),
        WM_LBUTTONDOWN => {
            let mut cursor = POINT::default();
            if GetCursorPos(&mut cursor).as_bool() {
                let app = app_mut();
                app.press_pos = (cursor.x, cursor.y);
                app.drag_offset = (
                    cursor.x - app.pet.pos.0,
                    cursor.y - app.pet.pos.1,
                );
                app.dragging = true;
            }
            let _ = SetCapture(hwnd);
        }
        WM_MOUSEMOVE => {
            let app = app_mut();
            if app.dragging {
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor).as_bool() {
                    app.pet.on_drag_to((
                        cursor.x - app.drag_offset.0,
                        cursor.y - app.drag_offset.1,
                    ));
                }
            }
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            let app = app_mut();
            app.dragging = false;
            let mut cursor = POINT::default();
            if GetCursorPos(&mut cursor).as_bool() {
                let dx = (cursor.x - app.press_pos.0) as f32;
                let dy = (cursor.y - app.press_pos.1) as f32;
                let dist = (dx * dx + dy * dy).sqrt();
                if is_click(dist) {
                    let lines = app.cfg.lines.clone();
                    app.pet.on_click(&mut app.rng, &lines);
                } else {
                    app.pet.on_release(app.work, app.cfg.snap_to_corner);
                }
            }
        }
        WM_RBUTTONUP => show_menu(hwnd),
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as usize;
            match id {
                ID_CYCLE_CORNER => cycle_corner(),
                ID_CYCLE_SIZE => cycle_size(),
                ID_QUIT => {
                    let _ = KillTimer(hwnd, 1);
                    let _ = DestroyMenuDefault();
                    PostQuitMessage(0);
                }
                _ => {}
            }
        }
        WM_DESTROY => {
            let _ = KillTimer(hwnd, 1);
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    LRESULT(0)
}

unsafe fn DestroyMenuDefault() {}

pub fn run(cfg: Config, base_sprite: Sprite, font: Font) -> ! {
    unsafe {
        let instance = GetModuleHandleW(None).expect("GetModuleHandleW failed");
        let class_name = wndclass_name();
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
        let work = work_area();
        let pet = new_pet(
            cfg.corner,
            work,
            (display_sprite.width, display_sprite.height),
        );

        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PCWSTR(class_name.as_ptr()),
            w!("晴歌"),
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

        APP = Some(App {
            cfg,
            font,
            base_sprite,
            display_sprite,
            pet,
            rng: Rng::new(0x9E37_79B9_7F4A_7C15),
            work,
            dragging: false,
            drag_offset: (0, 0),
            press_pos: (0, 0),
            last_tick: Instant::now(),
            hidden: false,
            hwnd,
        });

        let _ = SetTimer(hwnd, 1, 16, None);
        let _ = ShowWindow(hwnd, SW_SHOWNA);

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
        0,
    )
    .as_bool()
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
