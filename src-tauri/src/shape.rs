//! Hit-test geometry for the island rounded rectangle (`shape{w,h,r}`).
//! The island is anchored at the top-center of the overlay window.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct IslandShape {
    pub w: f64,
    pub h: f64,
    pub r: f64,
}

impl Default for IslandShape {
    fn default() -> Self {
        Self { w: 180.0, h: 36.0, r: 18.0 }
    }
}

impl IslandShape {
    pub fn sanitized(self, win_w: f64, win_h: f64) -> Self {
        let w = self.w.max(0.0).min(win_w.max(0.0));
        let h = self.h.max(0.0).min(win_h.max(0.0));
        let r = self.r.max(0.0).min(w * 0.5).min(h * 0.5);
        Self { w, h, r }
    }

    /// Point-in-rounded-rect hit test in window-local logical coordinates.
    pub fn contains(self, x: f64, y: f64, win_w: f64) -> bool {
        if self.w <= 0.0 || self.h <= 0.0 {
            return false;
        }
        let left = (win_w - self.w) * 0.5;
        let right = left + self.w;
        let top = 0.0;
        let bottom = self.h;
        if x < left || x > right || y < top || y > bottom {
            return false;
        }
        let r = self.r.max(0.0).min(self.w * 0.5).min(self.h * 0.5);
        if r <= 0.0 {
            return true;
        }
        // Check corner circles (bottom only: the top edge is flat, it grows from the screen edge)
        let cx = if x < left + r {
            Some(left + r)
        } else if x > right - r {
            Some(right - r)
        } else {
            None
        };
        let cy = if y > bottom - r {
            Some(bottom - r)
        } else {
            None
        };
        match (cx, cy) {
            (Some(cx), Some(cy)) => {
                let dx = x - cx;
                let dy = y - cy;
                dx * dx + dy * dy <= r * r + 1e-6
            }
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_test_inside_outside_and_corners() {
        let s = IslandShape { w: 200.0, h: 40.0, r: 20.0 };
        let win_w = 640.0;
        // Center is inside
        assert!(s.contains(320.0, 20.0, win_w));
        // Edges at mid-height are inside
        assert!(s.contains(220.0, 20.0, win_w));
        assert!(s.contains(420.0, 20.0, win_w));
        // Outside left/right/bottom
        assert!(!s.contains(219.0, 20.0, win_w));
        assert!(!s.contains(421.0, 20.0, win_w));
        assert!(!s.contains(320.0, 41.0, win_w));
        // Corner cutout (outside radius)
        assert!(!s.contains(221.0, 39.0, win_w));
        // The top edge is flat
        assert!(s.contains(221.0, 0.0, win_w));
        assert!(!s.contains(419.0, 39.0, win_w));
        // Just inside corner arc
        assert!(s.contains(230.0, 10.0, win_w));
    }

    #[test]
    fn zero_shape_contains_nothing() {
        let s = IslandShape { w: 0.0, h: 0.0, r: 0.0 };
        assert!(!s.contains(320.0, 0.0, 640.0));
    }
}
