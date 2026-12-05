use crate::clip;
use crate::color::Color;
use crate::geom::{Rect, Vec2};

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Rect {
        rect: Rect,
        color: Color,
    },
    Line {
        a: Vec2,
        b: Vec2,
        width: f32,
        color: Color,
    },
    Tri {
        a: Vec2,
        b: Vec2,
        c: Vec2,
        color: Color,
    },
    Text {
        pos: Vec2,
        text: String,
        size: f32,
        color: Color,
    },
}

// Pixel centre for an odd-width stroke, so a 1px line covers exactly one pixel row.
pub fn snap_stroke(v: f32, width: f32) -> f32 {
    if (width.round() as i32) % 2 == 1 {
        v.floor() + 0.5
    } else {
        v.round()
    }
}

#[derive(Clone, Debug, Default)]
pub struct DrawList {
    cmds: Vec<Cmd>,
    clips: Vec<Rect>,
}

impl DrawList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.cmds.clear();
        self.clips.clear();
    }

    pub fn clip(&self) -> Option<Rect> {
        self.clips.last().copied()
    }

    pub fn push_clip(&mut self, r: Rect) {
        let r = r.snapped();
        let next = match self.clip() {
            Some(c) => c.intersect(&r).unwrap_or_default(),
            None => r,
        };
        self.clips.push(next);
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
    }

    pub fn cmds(&self) -> &[Cmd] {
        &self.cmds
    }

    pub fn len(&self) -> usize {
        self.cmds.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cmds.is_empty()
    }

    pub fn append(&mut self, other: &mut DrawList) {
        self.cmds.append(&mut other.cmds);
    }

    pub fn push(&mut self, cmd: Cmd) {
        self.cmds.push(cmd);
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        let mut rect = rect.snapped();
        if let Some(c) = self.clip() {
            rect = rect.intersect(&c).unwrap_or_default();
        }
        if !rect.is_empty() && color.a > 0.0 {
            self.push(Cmd::Rect { rect, color });
        }
    }

    // Four non-overlapping bands inside the rect so alpha does not double at corners.
    pub fn stroke_rect(&mut self, rect: Rect, width: f32, color: Color) {
        let r = rect.snapped();
        let w = width.round().max(1.0).min(r.w * 0.5).min(r.h * 0.5);
        if w <= 0.0 {
            return;
        }
        self.fill_rect(Rect::new(r.x, r.y, r.w, w), color);
        self.fill_rect(Rect::new(r.x, r.bottom() - w, r.w, w), color);
        self.fill_rect(Rect::new(r.x, r.y + w, w, r.h - 2.0 * w), color);
        self.fill_rect(Rect::new(r.right() - w, r.y + w, w, r.h - 2.0 * w), color);
    }

    pub fn hline(&mut self, x0: f32, x1: f32, y: f32, width: f32, color: Color) {
        let (x0, x1) = (x0.min(x1), x0.max(x1));
        let w = width.round().max(1.0);
        let y = snap_stroke(y, w) - w * 0.5;
        self.fill_rect(Rect::new(x0, y, x1 - x0, w), color);
    }

    pub fn vline(&mut self, x: f32, y0: f32, y1: f32, width: f32, color: Color) {
        let (y0, y1) = (y0.min(y1), y0.max(y1));
        let w = width.round().max(1.0);
        let x = snap_stroke(x, w) - w * 0.5;
        self.fill_rect(Rect::new(x, y0, w, y1 - y0), color);
    }

    pub fn line(&mut self, a: Vec2, b: Vec2, width: f32, color: Color) {
        if a.y == b.y {
            self.hline(a.x, b.x, a.y, width, color);
        } else if a.x == b.x {
            self.vline(a.x, a.y, b.y, width, color);
        } else if color.a > 0.0 {
            let (a, b) = match self.clip() {
                Some(c) => match clip::clip_segment(a, b, &c) {
                    Some(ab) => ab,
                    None => return,
                },
                None => (a, b),
            };
            self.push(Cmd::Line { a, b, width, color });
        }
    }

    pub fn polyline(&mut self, points: &[Vec2], width: f32, color: Color) {
        for w in points.windows(2) {
            self.line(w[0], w[1], width, color);
        }
    }

    pub fn tri(&mut self, a: Vec2, b: Vec2, c: Vec2, color: Color) {
        self.convex_poly(&[a, b, c], color);
    }

    pub fn convex_poly(&mut self, points: &[Vec2], color: Color) {
        if color.a <= 0.0 {
            return;
        }
        let clipped;
        let points = match self.clip() {
            Some(c) => {
                clipped = clip::clip_polygon_rect(points, &c);
                &clipped[..]
            }
            None => points,
        };
        for i in 1..points.len().saturating_sub(1) {
            let (a, b, c) = (points[0], points[i], points[i + 1]);
            self.push(Cmd::Tri { a, b, c, color });
        }
    }

    // `pos.y` is the baseline; a clip keeps only lines whose box fits it vertically (1 px slack).
    pub fn text(&mut self, pos: Vec2, text: &str, size: f32, color: Color) {
        let (top, bottom) = (pos.y - size * 0.75, pos.y + size * 0.25);
        let visible = self.clip().is_none_or(|c| {
            top >= c.y - 1.0
                && bottom <= c.bottom() + 1.0
                && pos.x >= c.x - 1.0
                && pos.x < c.right()
        });
        if visible && !text.is_empty() && color.a > 0.0 {
            self.push(Cmd::Text {
                pos: Vec2::new(pos.x.round(), pos.y.round()),
                text: text.to_owned(),
                size,
                color,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_px_lines_and_borders_land_on_whole_pixels() {
        let mut dl = DrawList::new();
        dl.hline(0.0, 10.0, 4.7, 1.0, Color::WHITE);
        dl.stroke_rect(Rect::new(0.4, 0.4, 9.8, 9.8), 1.0, Color::WHITE);
        let rects: Vec<Rect> = dl
            .cmds()
            .iter()
            .filter_map(|c| match c {
                Cmd::Rect { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect();
        assert_eq!(rects[0], Rect::new(0.0, 4.0, 10.0, 1.0));
        assert_eq!(rects.len(), 5);
        let area: f32 = rects[1..].iter().map(|r| r.w * r.h).sum();
        assert_eq!(area, 40.0 - 4.0);
    }
}
