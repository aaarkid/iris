use crate::camera::Camera;
use crate::color::Color;
use crate::draw::DrawList;
use crate::geom::Rect;
use crate::plot::scale::{nice_ceil, ticks};

// Smallest 1-2-5 world step whose screen spacing is at least `min_px`.
pub fn grid_step(scale: f64, min_px: f64) -> f64 {
    nice_ceil(min_px / scale)
}

pub fn draw_grid(dl: &mut DrawList, cam: &Camera, view: Rect, min_px: f64, color: Color) {
    let step = grid_step(cam.scale, min_px);
    let (lo, hi) = cam.visible(view, 0.0);
    for x in ticks(lo[0], hi[0], step) {
        let sx = cam.to_screen(view, [x, 0.0]).x;
        dl.vline(sx, view.y, view.bottom(), 1.0, color);
    }
    for y in ticks(lo[1], hi[1], step) {
        let sy = cam.to_screen(view, [0.0, y]).y;
        dl.hline(view.x, view.right(), sy, 1.0, color);
    }
}
