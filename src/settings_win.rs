use std::cell::Cell;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetDC, GetTextExtentPoint32W, InvalidateRect, ReleaseDC, SelectObject, HGDIOBJ,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    CheckDlgButton, CheckRadioButton, InitCommonControlsEx, IsDlgButtonChecked, BST_CHECKED,
    BST_UNCHECKED, EM_SETLIMITTEXT, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, TBM_SETLINESIZE,
    TBM_SETPAGESIZE, TBM_SETPOS, TBM_SETRANGEMAX, TB_ENDTRACK,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateDialogParamW, DestroyWindow, GetDlgCtrlID, GetDlgItem, GetDlgItemTextW, IsDialogMessageW,
    MessageBoxW, PostQuitMessage, SendDlgItemMessageW, SendMessageW, SetDlgItemTextW,
    SetForegroundWindow, SetWindowTextW, ShowWindow, BN_CLICKED, IDCANCEL, IDOK, LBN_SELCHANGE,
    LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, LB_SETHORIZONTALEXTENT,
    MB_ICONERROR, MB_OK, MSG, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_GETFONT, WM_HSCROLL, WM_INITDIALOG,
    WM_NCDESTROY, WM_SETREDRAW, WM_USER,
};

use crate::config::{Corner, PetConfig};
use crate::settings::{self, PetChange};
use crate::window;

// Control IDs match the dialog resource in assets/settings.rc.
const DIALOG: u16 = 101;
const SCALE_DOWN: i32 = 110;
const SCALE_VALUE: i32 = 111;
const SCALE_UP: i32 = 112;
const ANIMATION: i32 = 113;
const ANIMATION_VALUE: i32 = 114;
const CORNERS: [(i32, Corner); 4] = [
    (120, Corner::TopLeft),
    (121, Corner::TopRight),
    (122, Corner::BottomLeft),
    (123, Corner::BottomRight),
];
const REMEMBER_POSITION: i32 = 124;
const SNAP: i32 = 125;
const LINES: i32 = 130;
const LINE_EDIT: i32 = 131;
const REMOVE_LINE: i32 = 132;
const RESET_LINES: i32 = 133;
const AUTO_START: i32 = 140;
const EXIT: i32 = 141;

const ADD_LINE: i32 = IDOK.0;
const CLOSE: i32 = IDCANCEL.0;

const LINE_LIMIT: usize = 511;
// commctrl.h defines this trackbar message as WM_USER.
const TBM_GETPOS: u32 = WM_USER;

#[derive(Clone, Copy)]
struct Panel {
    hwnd: HWND,
    pet: HWND,
}

thread_local! {
    static PANEL: Cell<Option<Panel>> = const { Cell::new(None) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

impl Panel {
    unsafe fn refresh(&self) {
        let Some(config) = window::pet_config(self.pet) else {
            return;
        };
        let title = wide(&format!("Deskling · {} 设置", config.name));
        let _ = SetWindowTextW(self.hwnd, PCWSTR(title.as_ptr()));
        self.refresh_options(&config);
        self.refresh_lines(&config.lines, None);
        self.refresh_auto_start();
    }

    unsafe fn refresh_options(&self, config: &PetConfig) {
        let scale = wide(&format!("{}×", config.scale));
        let _ = SetDlgItemTextW(self.hwnd, SCALE_VALUE, PCWSTR(scale.as_ptr()));

        SendDlgItemMessageW(
            self.hwnd,
            ANIMATION,
            TBM_SETPOS,
            WPARAM(1),
            LPARAM(settings::animation_step(config.anim_strength)),
        );
        self.show_animation_value(config.anim_strength);

        let selected = CORNERS.iter().find(|(_, corner)| *corner == config.corner);
        let checked = if config.pos.is_none() {
            selected.map_or(0, |(id, _)| *id)
        } else {
            0
        };
        let _ = CheckRadioButton(self.hwnd, CORNERS[0].0, CORNERS[3].0, checked);
        let _ = SetDlgItemTextW(
            self.hwnd,
            REMEMBER_POSITION,
            if config.pos.is_some() {
                w!("更新记住的位置")
            } else {
                w!("记住当前位置")
            },
        );
        set_checked(self.hwnd, SNAP, config.snap_to_corner);
    }

    unsafe fn show_animation_value(&self, value: f32) {
        let text = wide(&format!("{value:.2}"));
        let _ = SetDlgItemTextW(self.hwnd, ANIMATION_VALUE, PCWSTR(text.as_ptr()));
    }

    unsafe fn refresh_auto_start(&self) {
        set_checked(self.hwnd, AUTO_START, window::auto_start());
    }

    unsafe fn refresh_lines(&self, lines: &[String], selection: Option<usize>) {
        let Ok(list) = GetDlgItem(self.hwnd, LINES) else {
            return;
        };
        SendMessageW(list, WM_SETREDRAW, WPARAM(0), LPARAM(0));
        SendMessageW(list, LB_RESETCONTENT, WPARAM(0), LPARAM(0));
        let dc = GetDC(list);
        let font = SendMessageW(list, WM_GETFONT, WPARAM(0), LPARAM(0));
        let old_font = SelectObject(dc, HGDIOBJ(font.0 as *mut _));
        let mut width = 0;
        for line in lines {
            let text = wide(line);
            let result = SendMessageW(
                list,
                LB_ADDSTRING,
                WPARAM(0),
                LPARAM(text.as_ptr() as isize),
            );
            if result.0 < 0 {
                break;
            }
            let mut size = SIZE::default();
            if GetTextExtentPoint32W(dc, &text[..text.len() - 1], &mut size).as_bool() {
                width = width.max(size.cx + 8);
            }
        }
        let _ = SelectObject(dc, old_font);
        let _ = ReleaseDC(list, dc);
        SendMessageW(
            list,
            LB_SETHORIZONTALEXTENT,
            WPARAM(width as usize),
            LPARAM(0),
        );
        if let Some(index) = selection.filter(|&index| index < lines.len()) {
            SendMessageW(list, LB_SETCURSEL, WPARAM(index), LPARAM(0));
        }
        SendMessageW(list, WM_SETREDRAW, WPARAM(1), LPARAM(0));
        let _ = InvalidateRect(list, None, true);
        self.refresh_remove_button();
    }

    unsafe fn line_selection(&self) -> Option<usize> {
        let index = SendDlgItemMessageW(self.hwnd, LINES, LB_GETCURSEL, WPARAM(0), LPARAM(0));
        usize::try_from(index.0).ok()
    }

    unsafe fn refresh_remove_button(&self) {
        if let Ok(button) = GetDlgItem(self.hwnd, REMOVE_LINE) {
            let _ = EnableWindow(button, self.line_selection().is_some());
        }
    }

    unsafe fn edit_pet(&self, change: PetChange) -> Option<PetConfig> {
        match window::update_pet(self.pet, change) {
            Ok(config) => Some(config),
            Err(error) => {
                self.refresh_options_if_open();
                show_error(self.hwnd, w!("设置保存失败"), &error);
                None
            }
        }
    }

    unsafe fn refresh_options_if_open(&self) {
        if let Some(config) = window::pet_config(self.pet) {
            self.refresh_options(&config);
        }
    }

    unsafe fn command(&self, id: i32, notification: u32) -> bool {
        if id == LINES && notification == LBN_SELCHANGE {
            self.refresh_remove_button();
            return true;
        }
        if notification != BN_CLICKED {
            return false;
        }
        let change = match id {
            CLOSE => {
                let _ = DestroyWindow(self.hwnd);
                return true;
            }
            EXIT => {
                let _ = DestroyWindow(self.hwnd);
                PostQuitMessage(0);
                return true;
            }
            AUTO_START => {
                if let Err(error) = window::set_auto_start(is_checked(self.hwnd, AUTO_START)) {
                    show_error(self.hwnd, w!("设置保存失败"), &error);
                }
                self.refresh_auto_start();
                return true;
            }
            ADD_LINE => {
                let mut text = [0; LINE_LIMIT + 1];
                let len = GetDlgItemTextW(self.hwnd, LINE_EDIT, &mut text) as usize;
                let text = String::from_utf16_lossy(&text[..len]);
                if text.trim().is_empty() {
                    return true;
                }
                if let Some(config) = self.edit_pet(PetChange::AddLine(text)) {
                    let _ = SetDlgItemTextW(self.hwnd, LINE_EDIT, w!(""));
                    self.refresh_lines(&config.lines, config.lines.len().checked_sub(1));
                    if let Ok(edit) = GetDlgItem(self.hwnd, LINE_EDIT) {
                        let _ = SetFocus(edit);
                    }
                }
                return true;
            }
            REMOVE_LINE => {
                if let Some(index) = self.line_selection() {
                    if let Some(config) = self.edit_pet(PetChange::RemoveLine(index)) {
                        let selection = config
                            .lines
                            .len()
                            .checked_sub(1)
                            .map(|last| index.min(last));
                        if selection.is_none() {
                            if let Ok(edit) = GetDlgItem(self.hwnd, LINE_EDIT) {
                                let _ = SetFocus(edit);
                            }
                        }
                        self.refresh_lines(&config.lines, selection);
                    }
                }
                return true;
            }
            RESET_LINES => {
                if let Some(config) = self.edit_pet(PetChange::ResetLines) {
                    self.refresh_lines(&config.lines, None);
                }
                return true;
            }
            SCALE_DOWN => PetChange::ScaleDown,
            SCALE_UP => PetChange::ScaleUp,
            SNAP => PetChange::Snap(is_checked(self.hwnd, SNAP)),
            REMEMBER_POSITION => PetChange::RememberPosition,
            _ => {
                let Some((_, corner)) = CORNERS.iter().find(|(control, _)| id == *control) else {
                    return false;
                };
                PetChange::Corner(*corner)
            }
        };
        if let Some(config) = self.edit_pet(change) {
            self.refresh_options(&config);
        }
        true
    }
}

unsafe fn is_checked(hwnd: HWND, id: i32) -> bool {
    IsDlgButtonChecked(hwnd, id) == BST_CHECKED.0
}

unsafe fn set_checked(hwnd: HWND, id: i32, checked: bool) {
    let _ = CheckDlgButton(hwnd, id, if checked { BST_CHECKED } else { BST_UNCHECKED });
}

unsafe fn show_error(hwnd: HWND, title: PCWSTR, error: &str) {
    let text = wide(error);
    MessageBoxW(hwnd, PCWSTR(text.as_ptr()), title, MB_OK | MB_ICONERROR);
}

unsafe extern "system" fn dialog_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    match message {
        WM_INITDIALOG => {
            let panel = Panel {
                hwnd,
                pet: HWND(lparam.0 as *mut _),
            };
            PANEL.set(Some(panel));
            SendDlgItemMessageW(
                hwnd,
                LINE_EDIT,
                EM_SETLIMITTEXT,
                WPARAM(LINE_LIMIT),
                LPARAM(0),
            );
            SendDlgItemMessageW(
                hwnd,
                ANIMATION,
                TBM_SETRANGEMAX,
                WPARAM(0),
                LPARAM(settings::ANIMATION_STEPS),
            );
            SendDlgItemMessageW(hwnd, ANIMATION, TBM_SETLINESIZE, WPARAM(0), LPARAM(5));
            SendDlgItemMessageW(hwnd, ANIMATION, TBM_SETPAGESIZE, WPARAM(0), LPARAM(20));
            panel.refresh();
            1
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xffff) as i32;
            let notification = (wparam.0 >> 16) as u32;
            PANEL
                .get()
                .is_some_and(|panel| panel.hwnd == hwnd && panel.command(id, notification))
                as isize
        }
        WM_HSCROLL if lparam.0 != 0 && GetDlgCtrlID(HWND(lparam.0 as *mut _)) == ANIMATION => {
            if (wparam.0 & 0xffff) as u32 == TB_ENDTRACK {
                return 1;
            }
            if let Some(panel) = PANEL.get().filter(|panel| panel.hwnd == hwnd) {
                let position =
                    SendDlgItemMessageW(hwnd, ANIMATION, TBM_GETPOS, WPARAM(0), LPARAM(0));
                let value = settings::animation_value(position.0);
                if let Some(config) = panel.edit_pet(PetChange::Animation(value)) {
                    panel.show_animation_value(config.anim_strength);
                }
            }
            1
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            1
        }
        WM_NCDESTROY => {
            if PANEL.get().is_some_and(|panel| panel.hwnd == hwnd) {
                PANEL.set(None);
            }
            0
        }
        _ => 0,
    }
}

pub fn show(pet: HWND) {
    unsafe {
        if let Some(mut panel) = PANEL.get() {
            if panel.pet != pet {
                panel.pet = pet;
                PANEL.set(Some(panel));
                let _ = SetDlgItemTextW(panel.hwnd, LINE_EDIT, w!(""));
                panel.refresh();
            } else {
                panel.refresh_options_if_open();
                panel.refresh_auto_start();
            }
            let _ = SetForegroundWindow(panel.hwnd);
            return;
        }

        let controls = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        };
        if !InitCommonControlsEx(&controls).as_bool() {
            show_error(
                HWND::default(),
                w!("无法打开设置面板"),
                "无法初始化设置控件。",
            );
            return;
        }
        let dialog = GetModuleHandleW(None).and_then(|module| {
            CreateDialogParamW(
                HINSTANCE(module.0),
                PCWSTR(DIALOG as usize as *const u16),
                None,
                Some(dialog_proc),
                LPARAM(pet.0 as isize),
            )
        });
        match dialog {
            Ok(hwnd) => {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
            }
            Err(error) => show_error(HWND::default(), w!("无法打开设置面板"), &error.to_string()),
        }
    }
}

pub fn refresh_options(pet: HWND) {
    if let Some(panel) = PANEL.get().filter(|panel| panel.pet == pet) {
        unsafe { panel.refresh_options_if_open() };
    }
}

pub fn translate_message(msg: &MSG) -> bool {
    PANEL
        .get()
        .is_some_and(|panel| unsafe { IsDialogMessageW(panel.hwnd, msg).as_bool() })
}
