use crate::geom::{Rect, Vec2};
use crate::input::Input;

pub const ZOOM_STEP: f64 = 1.25;

// `scale` is screen pixels per world unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub center: [f64; 2],
    pub scale: f64,
    pub min_scale: f64,
    pub max_scale: f64,
    pub y_up: bool,
    drag: Option<Vec2>,
}

impl Default for Camera {
    fn default() -> Self {
        Self::new([0.0, 0.0], 1.0)
    }
}

impl Camera {
    pub fn new(center: [f64; 2], scale: f64) -> Self {
        Self {
            center,
            scale,
            min_scale: 1e-3,
            max_scale: 1e3,
            y_up: true,
            drag: None,
        }
    }

    fn y_sign(&self) -> f64 {
        if self.y_up {
            -1.0
        } else {
            1.0
        }
    }

    pub fn to_screen(&self, view: Rect, p: [f64; 2]) -> Vec2 {
        let c = view.center();
        Vec2::new(
            c.x + ((p[0] - self.center[0]) * self.scale) as f32,
            c.y + ((p[1] - self.center[1]) * self.scale * self.y_sign()) as f32,
        )
    }

    pub fn to_world(&self, view: Rect, s: Vec2) -> [f64; 2] {
        let c = view.center();
        [
            self.center[0] + f64::from(s.x - c.x) / self.scale,
            self.center[1] + f64::from(s.y - c.y) / self.scale * self.y_sign(),
        ]
    }

    // Solve for the centre that keeps the anchor under `at` after rescaling.
    pub fn zoom_at(&mut self, view: Rect, notches: f64, at: Vec2) {
        let anchor = self.to_world(view, at);
        self.scale = (self.scale * ZOOM_STEP.powf(notches)).clamp(self.min_scale, self.max_scale);
        let c = view.center();
        self.center = [
            anchor[0] - f64::from(at.x - c.x) / self.scale,
            anchor[1] - f64::from(at.y - c.y) / self.scale * self.y_sign(),
        ];
    }

    pub fn pan_px(&mut self, d: Vec2) {
        self.center[0] -= f64::from(d.x) / self.scale;
        self.center[1] -= f64::from(d.y) / self.scale * self.y_sign();
    }

    pub fn fit(
        &mut self,
        view: Rect,
        pts: impl IntoIterator<Item = [f64; 2]>,
        fill: f64,
        min_extent: f64,
    ) {
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in pts {
            for i in 0..2 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        if !lo[0].is_finite() {
            return;
        }
        self.center = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5];
        let w = (hi[0] - lo[0]).max(min_extent);
        let h = (hi[1] - lo[1]).max(min_extent);
        let s = (f64::from(view.w) / w).min(f64::from(view.h) / h) * fill;
        self.scale = s.clamp(self.min_scale, self.max_scale);
    }

    pub fn visible(&self, view: Rect, margin_px: f32) -> ([f64; 2], [f64; 2]) {
        let a = self.to_world(view, Vec2::new(view.x - margin_px, view.y - margin_px));
        let b = self.to_world(
            view,
            Vec2::new(view.right() + margin_px, view.bottom() + margin_px),
        );
        (
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        )
    }

    pub fn handle(&mut self, view: Rect, input: &Input) -> bool {
        let mut moved = false;
        if input.pressed && view.contains(input.mouse) {
            self.drag = Some(input.mouse);
        } else if let Some(last) = self.drag.filter(|_| input.down) {
            let d = input.mouse - last;
            if d != Vec2::ZERO {
                self.pan_px(d);
                moved = true;
            }
            self.drag = Some(input.mouse);
        }
        if !input.down {
            self.drag = None;
        }
        if input.wheel != 0.0 && view.contains(input.mouse) {
            self.zoom_at(view, f64::from(input.wheel.signum()), input.mouse);
            moved = true;
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_keeps_the_point_under_the_pointer() {
        let view = Rect::new(100.0, 0.0, 1200.0, 800.0);
        let mut cam = Camera::new([-500.0, 1200.0], 0.2);
        let at = Vec2::new(900.0, 130.0);
        let anchor = cam.to_world(view, at);
        for n in [1.0, 3.0, -2.0, 0.5, 100.0] {
            cam.zoom_at(view, n, at);
            let s = cam.to_screen(view, anchor);
            assert!((s - at).length() < 1e-2, "notches {n}");
        }
        assert_eq!(cam.scale, cam.max_scale);
    }
}
