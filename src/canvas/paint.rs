use super::layer::Layer;
use super::tiles::{overlaps, FillChunk, StrokeRun, P2};
use crate::camera::Camera;
use crate::clip;
use crate::color::Color;
use crate::draw::{Cmd, DrawList};
use crate::geom::{Rect, Vec2};

// Screen rect painted into: the view narrowed by any clip already on the list.
fn target(dl: &DrawList, view: Rect) -> Option<Rect> {
    match dl.clip() {
        Some(c) => c.intersect(&view),
        None => Some(view),
    }
}

// World box of a screen rect grown by `margin_px`; a negative margin gives the safe interior.
fn world_box(cam: &Camera, view: Rect, r: Rect, margin_px: f32) -> (P2, P2) {
    let a = cam.to_world(view, Vec2::new(r.x - margin_px, r.y - margin_px));
    let b = cam.to_world(
        view,
        Vec2::new(r.right() + margin_px, r.bottom() + margin_px),
    );
    (
        [a[0].min(b[0]) as f32, a[1].min(b[1]) as f32],
        [a[0].max(b[0]) as f32, a[1].max(b[1]) as f32],
    )
}

fn inside(lo: P2, hi: P2, box_lo: P2, box_hi: P2) -> bool {
    lo[0] >= box_lo[0] && lo[1] >= box_lo[1] && hi[0] <= box_hi[0] && hi[1] <= box_hi[1]
}

fn project(cam: &Camera, view: Rect, p: P2) -> Vec2 {
    cam.to_screen(view, [f64::from(p[0]), f64::from(p[1])])
}

// Chunks off screen are skipped whole; chunks fully inside skip clipping.
pub fn paint_fills(
    dl: &mut DrawList,
    cam: &Camera,
    view: Rect,
    chunks: &[FillChunk],
    color: Color,
) {
    let Some(r) = target(dl, view).filter(|_| color.a > 0.0) else {
        return;
    };
    let (lo, hi) = world_box(cam, view, r, 1.0);
    let (in_lo, in_hi) = world_box(cam, view, r, -1.0);
    for chunk in chunks.iter().filter(|c| overlaps(c.lo, c.hi, lo, hi)) {
        let whole = inside(chunk.lo, chunk.hi, in_lo, in_hi);
        for t in chunk.verts.as_chunks::<3>().0 {
            let p = [
                project(cam, view, t[0]),
                project(cam, view, t[1]),
                project(cam, view, t[2]),
            ];
            if whole {
                dl.push(Cmd::Tri {
                    a: p[0],
                    b: p[1],
                    c: p[2],
                    color,
                });
                continue;
            }
            let poly = clip::clip_polygon_rect(&p, &r);
            for i in 1..poly.len().saturating_sub(1) {
                dl.push(Cmd::Tri {
                    a: poly[0],
                    b: poly[i],
                    c: poly[i + 1],
                    color,
                });
            }
        }
    }
}

pub fn paint_strokes(
    dl: &mut DrawList,
    cam: &Camera,
    view: Rect,
    runs: &[StrokeRun],
    width: f32,
    color: Color,
) {
    let Some(r) = target(dl, view).filter(|_| color.a > 0.0) else {
        return;
    };
    let (lo, hi) = world_box(cam, view, r, width);
    let (in_lo, in_hi) = world_box(cam, view, r, -width);
    for run in runs.iter().filter(|s| overlaps(s.lo, s.hi, lo, hi)) {
        let whole = inside(run.lo, run.hi, in_lo, in_hi);
        let mut prev: Option<Vec2> = None;
        for v in &run.pts {
            let b = project(cam, view, *v);
            if let Some(a) = prev {
                let seg = if whole {
                    Some((a, b))
                } else {
                    clip::clip_segment(a, b, &r)
                };
                if let Some((a, b)) = seg.filter(|(a, b)| a != b) {
                    dl.push(Cmd::Line { a, b, width, color });
                }
            }
            prev = Some(b);
        }
    }
}

pub fn paint_layer(dl: &mut DrawList, cam: &Camera, view: Rect, layer: &Layer, stroke_width: f32) {
    if layer.visible {
        paint_fills(dl, cam, view, &layer.fills, layer.fill);
        paint_strokes(dl, cam, view, &layer.strokes, stroke_width, layer.stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::tiles::{bounds, runs};

    #[test]
    fn world_geometry_never_leaves_the_view() {
        let view = Rect::new(100.0, 50.0, 200.0, 100.0);
        let cam = Camera::new([0.0, 0.0], 1.0);
        let big = vec![[-1000.0, -1000.0], [1000.0, -1000.0], [0.0, 1000.0]];
        let far = vec![[5000.0, 5000.0], [5001.0, 5000.0], [5000.0, 5001.0]];
        let chunks: Vec<FillChunk> = [big, far]
            .into_iter()
            .map(|verts| {
                let (lo, hi) = bounds(&verts);
                FillChunk { lo, hi, verts }
            })
            .collect();
        let mut line = Vec::new();
        runs(&[[-500.0, 10.0], [500.0, 10.0]], false, &mut line);
        let mut dl = DrawList::new();
        dl.push_clip(Rect::new(0.0, 0.0, 150.0, 400.0));
        paint_fills(&mut dl, &cam, view, &chunks, Color::WHITE);
        paint_strokes(&mut dl, &cam, view, &line, 1.0, Color::WHITE);
        let clip = Rect::new(100.0, 50.0, 50.0, 100.0);
        let ok = |p: &Vec2| {
            p.x >= clip.x - 1e-3
                && p.x <= clip.right() + 1e-3
                && p.y >= clip.y - 1e-3
                && p.y <= clip.bottom() + 1e-3
        };
        let mut lines = 0;
        for c in dl.cmds() {
            match c {
                Cmd::Tri { a, b, c, .. } => assert!(ok(a) && ok(b) && ok(c)),
                Cmd::Line { a, b, .. } => {
                    assert!(ok(a) && ok(b));
                    lines += 1;
                }
                _ => {}
            }
        }
        assert_eq!(lines, 1);
        assert!(dl.len() >= 3);
    }
}
