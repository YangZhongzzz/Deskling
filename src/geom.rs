use crate::config::Corner;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn corner(&self, c: Corner) -> (i32, i32) {
        match c {
            Corner::BottomRight => (self.right(), self.bottom()),
            Corner::BottomLeft => (self.x, self.bottom()),
            Corner::TopRight => (self.right(), self.y),
            Corner::TopLeft => (self.x, self.y),
        }
    }

    pub fn nearest_corner(&self, x: i32, y: i32) -> (i32, i32) {
        let corners = [
            (self.x, self.y),
            (self.right(), self.y),
            (self.x, self.bottom()),
            (self.right(), self.bottom()),
        ];
        corners
            .iter()
            .min_by_key(|(cx, cy)| {
                let dx = cx - x;
                let dy = cy - y;
                dx * dx + dy * dy
            })
            .copied()
            .unwrap_or((0, 0))
    }
}

pub fn point_in_rects(p: (i32, i32), rects: &[Rect]) -> bool {
    rects
        .iter()
        .any(|r| p.0 >= r.x && p.0 < r.right() && p.1 >= r.y && p.1 < r.bottom())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corner_and_nearest() {
        let r = Rect { x: 0, y: 0, w: 1920, h: 1080 };
        assert_eq!(r.corner(Corner::BottomRight), (1920, 1080));
        assert_eq!(r.nearest_corner(1700, 900), (1920, 1080));
        assert_eq!(r.nearest_corner(100, 80), (0, 0));
    }

    #[test]
    fn point_in_rects_multi_monitor() {
        let rects = [
            Rect { x: 0, y: 0, w: 1920, h: 1080 },
            Rect { x: -1920, y: 0, w: 1920, h: 1080 },
        ];
        assert!(point_in_rects((100, 80), &rects));
        assert!(point_in_rects((-100, 80), &rects));
        assert!(!point_in_rects((5000, 80), &rects));
    }
}
