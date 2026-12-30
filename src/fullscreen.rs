use crate::geom::Rect;

pub fn is_covering_fullscreen(win: Rect, mon: Rect) -> bool {
    win.x <= mon.x
        && win.y <= mon.y
        && win.right() >= mon.right()
        && win.bottom() >= mon.bottom()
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
}
