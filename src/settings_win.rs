#![cfg(windows)]

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Once;

use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2Controller, ICoreWebView2Controller2,
    COREWEBVIEW2_COLOR, COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC,
};
use webview2_com::{
    take_pwstr, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, WebMessageReceivedEventHandler,
};
use windows::core::{w, Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::EventRegistrationToken;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, LoadCursorW, LoadImageW,
    MessageBoxW, PostQuitMessage, RegisterClassW, SetForegroundWindow, SetWindowPos,
    SetWindowTextW, ShowWindow, CS_HREDRAW, CS_VREDRAW, HICON, IDC_ARROW, IMAGE_ICON,
    LR_DEFAULTSIZE, LR_SHARED, MB_ICONERROR, MB_OK, MINMAXINFO, MSG, SWP_NOACTIVATE, SWP_NOZORDER,
    SW_RESTORE, SW_SHOW, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_GETMINMAXINFO, WM_SETFOCUS,
    WM_SIZE, WNDCLASSW, WS_CAPTION, WS_CLIPCHILDREN, WS_EX_APPWINDOW, WS_MINIMIZEBOX,
    WS_OVERLAPPED, WS_SIZEBOX, WS_SYSMENU,
};

use crate::settings::{HostMessage, PetChange, SettingsAction, SettingsSnapshot};
use crate::{config, webview_loader, window};

const WINDOW_CLASS: PCWSTR = w!("DesklingSettingsWebViewWindow");
const DEFAULT_WIDTH_DIP: i32 = 720;
const DEFAULT_HEIGHT_DIP: i32 = 560;
const MIN_WIDTH_DIP: i32 = 620;
const MIN_HEIGHT_DIP: i32 = 480;

// Colors matching the Qingge ice-blue card theme (Win32 COLORREF is 0x00BBGGRR).
const BG_COLORREF: COLORREF = COLORREF(0x00FF_F8_F2); // #F2F8FF
const CAPTION_COLORREF: COLORREF = COLORREF(0x00FE_F3_EA); // #EAF3FE
const CAPTION_TEXT_COLORREF: COLORREF = COLORREF(0x004A_36_25); // #25364A
const BORDER_COLORREF: COLORREF = COLORREF(0x00F6_E4_D1); // #D1E4F6

const SETTINGS_HTML: &str = include_str!("../assets/settings/index.html");
const SETTINGS_CSS: &str = include_str!("../assets/settings/style.css");
const SETTINGS_JS: &str = include_str!("../assets/settings/app.js");

struct PanelState {
    hwnd: HWND,
    pet: HWND,
    avatar_data_url: String,
    controller: Option<ICoreWebView2Controller>,
    webview: Option<ICoreWebView2>,
    page_ready: bool,
}

thread_local! {
    static PANEL: RefCell<Option<PanelState>> = const { RefCell::new(None) };
}

static REGISTER_CLASS: Once = Once::new();

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn scale_dip(hwnd: HWND, dip: i32) -> i32 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let dpi = if dpi == 0 { 96 } else { dpi as i32 };
    (dip * dpi + 48) / 96
}

fn build_bundled_html() -> String {
    SETTINGS_HTML
        .replace("/*__DESKLING_CSS__*/", SETTINGS_CSS)
        .replace("/*__DESKLING_JS__*/", SETTINGS_JS)
}

fn webview_user_data_dir() -> PathBuf {
    let base = config::config_path()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("webview2")
}

fn current_snapshot(pet: HWND, avatar_data_url: &str) -> Option<SettingsSnapshot> {
    let pet_cfg = window::pet_config(pet)?;
    Some(SettingsSnapshot {
        pet: pet_cfg,
        auto_start: window::auto_start(),
        avatar_data_url: avatar_data_url.to_string(),
        config_path: config::config_path().to_string_lossy().to_string(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

fn post_host_message(webview: &ICoreWebView2, msg: &HostMessage) {
    if let Ok(json) = serde_json::to_string(msg) {
        let wide_json = wide(&json);
        unsafe {
            let _ = webview.PostWebMessageAsJson(PCWSTR(wide_json.as_ptr()));
        }
    }
}

fn update_window_title(hwnd: HWND, pet_name: &str) {
    let title = wide(&format!("Deskling · {pet_name} 设置"));
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(title.as_ptr()));
    }
}

fn push_state_if_ready() {
    PANEL.with(|slot| {
        let borrow = slot.borrow();
        let Some(panel) = borrow.as_ref() else {
            return;
        };
        if let Some(snapshot) = current_snapshot(panel.pet, &panel.avatar_data_url) {
            update_window_title(panel.hwnd, &snapshot.pet.name);
            if panel.page_ready {
                if let Some(webview) = panel.webview.as_ref() {
                    post_host_message(webview, &HostMessage::State { snapshot });
                }
            }
        }
    });
}

fn push_toast(level: &str, message: String) {
    PANEL.with(|slot| {
        let borrow = slot.borrow();
        let Some(panel) = borrow.as_ref() else {
            return;
        };
        if let Some(webview) = panel.webview.as_ref() {
            post_host_message(
                webview,
                &HostMessage::Toast {
                    level: level.to_string(),
                    message,
                },
            );
        }
    });
}

fn handle_web_action(raw_json: &str) {
    let action: SettingsAction = match serde_json::from_str(raw_json) {
        Ok(a) => a,
        Err(_) => return,
    };

    let Some((hwnd, pet)) = PANEL.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|panel| (panel.hwnd, panel.pet))
    }) else {
        return;
    };

    match action {
        SettingsAction::Ready => {
            PANEL.with(|slot| {
                if let Some(panel) = slot.borrow_mut().as_mut() {
                    panel.page_ready = true;
                }
            });
            push_state_if_ready();
        }
        SettingsAction::PreviewAnimation { value } => {
            window::preview_animation(pet, value);
        }
        SettingsAction::PreviewLine { text } => {
            window::preview_line(pet, text);
        }
        SettingsAction::PokePet => {
            window::poke_pet(pet);
        }
        SettingsAction::TriggerAction { action } => {
            window::trigger_action(pet, action);
        }
        SettingsAction::SetAutoStart { enabled } => {
            if let Err(error) = window::set_auto_start(enabled) {
                push_toast("error", format!("开机自启设置失败：{error}"));
            }
            push_state_if_ready();
        }
        SettingsAction::OpenConfigDir => {
            if let Err(error) = window::open_config_dir() {
                push_toast("error", format!("无法打开配置目录：{error}"));
            }
        }
        SettingsAction::QuitApp => unsafe {
            let _ = DestroyWindow(hwnd);
            PostQuitMessage(0);
        },
        other => {
            let change = match other {
                SettingsAction::Rename { name } => PetChange::Rename(name),
                SettingsAction::SetScale { scale } => PetChange::SetScale(scale),
                SettingsAction::SetAnimation { value } => PetChange::Animation(value),
                SettingsAction::SetCorner { corner } => PetChange::Corner(corner),
                SettingsAction::RememberPosition => PetChange::RememberPosition,
                SettingsAction::SetSnap { enabled } => PetChange::Snap(enabled),
                SettingsAction::SetHideOnFullscreen { enabled } => {
                    PetChange::HideOnFullscreen(enabled)
                }
                SettingsAction::SetIdleActions { enabled } => PetChange::IdleActions(enabled),
                SettingsAction::AddLine { text } => PetChange::AddLine(text),
                SettingsAction::RemoveLine { index } => PetChange::RemoveLine(index),
                SettingsAction::ResetLines => PetChange::ResetLines,
                _ => return,
            };
            if let Err(error) = window::update_pet(pet, change) {
                push_toast("error", format!("设置保存失败：{error}"));
            }
            push_state_if_ready();
        }
    }
}

unsafe fn sync_controller_bounds(hwnd: HWND, controller: &ICoreWebView2Controller) {
    let mut rect = RECT::default();
    if GetClientRect(hwnd, &mut rect).is_ok() {
        let _ = controller.SetBounds(rect);
    }
}

unsafe fn apply_dwm_chrome(hwnd: HWND) {
    let corner = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const _,
        std::mem::size_of_val(&corner) as u32,
    );
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_CAPTION_COLOR,
        &CAPTION_COLORREF as *const _ as *const _,
        std::mem::size_of_val(&CAPTION_COLORREF) as u32,
    );
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_TEXT_COLOR,
        &CAPTION_TEXT_COLORREF as *const _ as *const _,
        std::mem::size_of_val(&CAPTION_TEXT_COLORREF) as u32,
    );
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        &BORDER_COLORREF as *const _ as *const _,
        std::mem::size_of_val(&BORDER_COLORREF) as u32,
    );
}

unsafe fn show_error(hwnd: HWND, title: PCWSTR, error: &str) {
    let text = wide(error);
    MessageBoxW(hwnd, PCWSTR(text.as_ptr()), title, MB_OK | MB_ICONERROR);
}

unsafe fn init_webview(hwnd: HWND) {
    let user_data_dir = webview_user_data_dir();
    let _ = std::fs::create_dir_all(&user_data_dir);

    let env_handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |result, env| {
            if let Err(err) = result {
                show_error(
                    hwnd,
                    w!("无法初始化设置界面"),
                    &format!("创建 WebView2 环境失败：{err}"),
                );
                let _ = DestroyWindow(hwnd);
                return Ok(());
            }
            let Some(env) = env else {
                show_error(hwnd, w!("无法初始化设置界面"), "WebView2 环境为空。");
                let _ = DestroyWindow(hwnd);
                return Ok(());
            };

            let ctrl_handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                move |result, controller| {
                    if let Err(err) = result {
                        show_error(
                            hwnd,
                            w!("无法初始化设置界面"),
                            &format!("创建 WebView2 控制器失败：{err}"),
                        );
                        let _ = DestroyWindow(hwnd);
                        return Ok(());
                    }
                    let Some(controller) = controller else {
                        return Ok(());
                    };

                    // If the window was already closed while WebView2 was initializing, close cleanly.
                    let still_open = PANEL.with(|slot| {
                        slot.borrow()
                            .as_ref()
                            .is_some_and(|panel| panel.hwnd == hwnd)
                    });
                    if !still_open {
                        let _ = controller.Close();
                        return Ok(());
                    }

                    if let Ok(ctrl2) = controller.cast::<ICoreWebView2Controller2>() {
                        let _ = ctrl2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                            A: 255,
                            R: 0xF2,
                            G: 0xF8,
                            B: 0xFF,
                        });
                    }
                    sync_controller_bounds(hwnd, &controller);
                    let _ = controller.SetIsVisible(true);

                    if let Ok(webview) = controller.CoreWebView2() {
                        if let Ok(settings) = webview.Settings() {
                            let _ = settings.SetAreDefaultContextMenusEnabled(false);
                            let _ = settings.SetIsStatusBarEnabled(false);
                            let _ = settings.SetIsZoomControlEnabled(false);
                            let _ = settings.SetAreDevToolsEnabled(cfg!(debug_assertions));
                        }

                        let mut token = EventRegistrationToken::default();
                        let msg_handler = WebMessageReceivedEventHandler::create(Box::new(
                            move |_webview, args| {
                                if let Some(args) = args {
                                    let mut raw = PWSTR::null();
                                    if args.WebMessageAsJson(&mut raw).is_ok() {
                                        let json = take_pwstr(raw);
                                        handle_web_action(&json);
                                    }
                                }
                                Ok(())
                            },
                        ));
                        let _ = webview.add_WebMessageReceived(&msg_handler, &mut token);

                        let html = wide(&build_bundled_html());
                        let _ = webview.NavigateToString(PCWSTR(html.as_ptr()));

                        PANEL.with(|slot| {
                            if let Some(panel) = slot.borrow_mut().as_mut() {
                                if panel.hwnd == hwnd {
                                    panel.controller = Some(controller.clone());
                                    panel.webview = Some(webview);
                                }
                            }
                        });
                    }
                    let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                    Ok(())
                },
            ));

            if let Err(err) = env.CreateCoreWebView2Controller(hwnd, &ctrl_handler) {
                show_error(
                    hwnd,
                    w!("无法初始化设置界面"),
                    &format!("启动 WebView2 视图失败：{err}"),
                );
                let _ = DestroyWindow(hwnd);
            }
            Ok(())
        },
    ));

    if let Err(err) = webview_loader::create_environment(&user_data_dir, &env_handler) {
        show_error(hwnd, w!("无法打开设置界面"), &err);
        let _ = DestroyWindow(hwnd);
    }
}

unsafe fn register_window_class(instance: HINSTANCE) {
    REGISTER_CLASS.call_once(|| {
        let icon = LoadImageW(
            instance,
            PCWSTR(1usize as *const u16),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        )
        .ok()
        .map(|h| HICON(h.0))
        .unwrap_or_default();

        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let bg_brush = CreateSolidBrush(BG_COLORREF);

        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(settings_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: icon,
            hCursor: cursor,
            hbrBackground: bg_brush,
            lpszMenuName: PCWSTR::null(),
            lpszClassName: WINDOW_CLASS,
        };
        let _ = RegisterClassW(&wc);
    });
}

unsafe extern "system" fn settings_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_SIZE => {
            PANEL.with(|slot| {
                if let Some(panel) = slot.borrow().as_ref().filter(|p| p.hwnd == hwnd) {
                    if let Some(ctrl) = panel.controller.as_ref() {
                        sync_controller_bounds(hwnd, ctrl);
                    }
                }
            });
            LRESULT(0)
        }
        WM_SETFOCUS => {
            PANEL.with(|slot| {
                if let Some(panel) = slot.borrow().as_ref().filter(|p| p.hwnd == hwnd) {
                    if let Some(ctrl) = panel.controller.as_ref() {
                        let _ = ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                    }
                }
            });
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            mmi.ptMinTrackSize.x = scale_dip(hwnd, MIN_WIDTH_DIP);
            mmi.ptMinTrackSize.y = scale_dip(hwnd, MIN_HEIGHT_DIP);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let suggested = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            PANEL.with(|slot| {
                if let Some(panel) = slot.borrow().as_ref().filter(|p| p.hwnd == hwnd) {
                    if let Some(ctrl) = panel.controller.as_ref() {
                        sync_controller_bounds(hwnd, ctrl);
                    }
                }
            });
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let closed = PANEL.with(|slot| {
                let mut borrow = slot.borrow_mut();
                if borrow.as_ref().is_some_and(|p| p.hwnd == hwnd) {
                    borrow.take()
                } else {
                    None
                }
            });
            if let Some(panel) = closed {
                if let Some(ctrl) = panel.controller {
                    let _ = ctrl.Close();
                }
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn show(pet: HWND) {
    unsafe {
        let already_open = PANEL.with(|slot| {
            let mut borrow = slot.borrow_mut();
            if let Some(panel) = borrow.as_mut() {
                if panel.pet != pet {
                    panel.pet = pet;
                    panel.avatar_data_url = window::pet_avatar_data_url(pet);
                }
                let hwnd = panel.hwnd;
                Some(hwnd)
            } else {
                None
            }
        });

        if let Some(hwnd) = already_open {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
            push_state_if_ready();
            return;
        }

        let Ok(module) = GetModuleHandleW(None) else {
            return;
        };
        let instance = HINSTANCE(module.0);
        register_window_class(instance);

        let pet_name = window::pet_config(pet)
            .map(|c| c.name)
            .unwrap_or_else(|| "晴歌".to_string());
        let title = wide(&format!("Deskling · {pet_name} 设置"));

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_SIZEBOX | WS_CLIPCHILDREN;
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_APPWINDOW,
            WINDOW_CLASS,
            PCWSTR(title.as_ptr()),
            style,
            0,
            0,
            DEFAULT_WIDTH_DIP,
            DEFAULT_HEIGHT_DIP,
            None,
            None,
            instance,
            None,
        ) else {
            show_error(HWND::default(), w!("无法打开设置界面"), "创建设置窗口失败。");
            return;
        };

        // Size & center on the monitor where the pet lives, respecting DPI.
        let width = scale_dip(hwnd, DEFAULT_WIDTH_DIP);
        let height = scale_dip(hwnd, DEFAULT_HEIGHT_DIP);
        let mon = MonitorFromWindow(pet, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (x, y) = if GetMonitorInfoW(mon, &mut mi).as_bool() {
            let work = mi.rcWork;
            (
                work.left + ((work.right - work.left) - width) / 2,
                work.top + ((work.bottom - work.top) - height) / 2,
            )
        } else {
            (120, 120)
        };
        let _ = SetWindowPos(hwnd, None, x, y, width, height, SWP_NOZORDER);
        apply_dwm_chrome(hwnd);

        let avatar_data_url = window::pet_avatar_data_url(pet);
        PANEL.with(|slot| {
            *slot.borrow_mut() = Some(PanelState {
                hwnd,
                pet,
                avatar_data_url,
                controller: None,
                webview: None,
                page_ready: false,
            });
        });

        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        init_webview(hwnd);
    }
}

pub fn refresh_options(pet: HWND) {
    let matches = PANEL.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|panel| panel.pet == pet)
    });
    if matches {
        push_state_if_ready();
    }
}

pub fn translate_message(_msg: &MSG) -> bool {
    false
}
