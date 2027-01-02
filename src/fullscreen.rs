use crate::geom::Rect;

const IGNORED_SHELL_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
];

pub fn is_ignored_shell_class(class_name: &str) -> bool {
    let trimmed = class_name.trim();
    IGNORED_SHELL_CLASSES
        .iter()
        .any(|ignored| ignored.eq_ignore_ascii_case(trimmed))
}

pub fn is_covering_fullscreen(win: Rect, mon: Rect) -> bool {
    mon.w > 0
        && mon.h > 0
        && win.x <= mon.x
        && win.y <= mon.y
        && win.right() >= mon.right()
        && win.bottom() >= mon.bottom()
}

pub fn should_hide_for_foreground(
    class_name: &str,
    same_process: bool,
    same_monitor: bool,
    win: Rect,
    mon: Rect,
) -> bool {
    if same_process || !same_monitor || is_ignored_shell_class(class_name) {
        return false;
    }
    is_covering_fullscreen(win, mon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covering_fullscreen_only_when_equal() {
        let mon = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        assert!(is_covering_fullscreen(mon, mon));
        assert!(!is_covering_fullscreen(
            Rect {
                x: 100,
                y: 100,
                w: 900,
                h: 700,
            },
            mon
        ));
    }

    #[test]
    fn desktop_and_shell_windows_never_hide_pet() {
        let mon = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        assert!(!should_hide_for_foreground("Progman", false, true, mon, mon));
        assert!(!should_hide_for_foreground("WorkerW", false, true, mon, mon));
        assert!(!should_hide_for_foreground("workerw", false, true, mon, mon));
        assert!(!should_hide_for_foreground(
            "Shell_TrayWnd",
            false,
            true,
            mon,
            mon
        ));
    }

    #[test]
    fn self_process_and_other_monitor_do_not_hide_pet() {
        let mon = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        assert!(!should_hide_for_foreground("GameWindow", true, true, mon, mon));
        assert!(!should_hide_for_foreground("GameWindow", false, false, mon, mon));
        assert!(should_hide_for_foreground("GameWindow", false, true, mon, mon));
    }
}
