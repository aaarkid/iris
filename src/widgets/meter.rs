use crate::color::Color;
use crate::draw::DrawList;
use crate::geom::Rect;
use crate::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PeakHold {
    pub value: f32,
    pub hold_s: f32,
    pub fall_per_s: f32,
    age_s: f32,
}

impl PeakHold {
    pub fn new(hold_s: f32, fall_per_s: f32) -> Self {
        Self {
            value: 0.0,
            hold_s,
            fall_per_s,
            age_s: 0.0,
        }
    }

    pub fn update(&mut self, v: f32, dt: f32) -> f32 {
        if !v.is_finite() {
            return self.value;
        }
        if v >= self.value {
            self.value = v;
            self.age_s = 0.0;
        } else {
            self.age_s += dt;
            if self.age_s > self.hold_s {
                self.value = (self.value - self.fall_per_s * dt).max(v);
            }
        }
        self.value
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grow {
    #[default]
    Up,
    Right,
}

fn zone(theme: &Theme, k: f32) -> Color {
    match k.abs() {
        x if x >= 1.0 => theme.alarm,
        x if x >= 0.8 => theme.warn,
        _ => theme.ok,
    }
}

pub fn bar_meter(
    dl: &mut DrawList,
    theme: &Theme,
    r: Rect,
    value: f32,
    peak: Option<f32>,
    full: f32,
    grow: Grow,
) {
    let r = r.snapped();
    let inner = r.inset(1.0);
    let k = |v: f32| {
        if full > 0.0 && v.is_finite() {
            (v / full).clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let fill = zone(theme, k(value));
    dl.fill_rect(r, theme.surface);
    let span = |len: f32, v: f32| (len * k(v)).round();
    match grow {
        Grow::Up => {
            let h = span(inner.h, value);
            dl.fill_rect(Rect::new(inner.x, inner.bottom() - h, inner.w, h), fill);
            if let Some(p) = peak {
                let y = (inner.bottom() - span(inner.h, p) - 2.0).max(inner.y);
                dl.fill_rect(Rect::new(inner.x, y, inner.w, 2.0), theme.text);
            }
        }
        Grow::Right => {
            let w = span(inner.w, value);
            dl.fill_rect(Rect::new(inner.x, inner.y, w, inner.h), fill);
            if let Some(p) = peak {
                let x = (inner.x + span(inner.w, p)).min(inner.right() - 2.0);
                dl.fill_rect(Rect::new(x, inner.y, 2.0, inner.h), theme.text);
            }
        }
    }
    dl.stroke_rect(r, 1.0, theme.line);
}

// Zero sits on the middle pixel row (or column); `peaks` are (low, high).
pub fn bipolar_meter(
    dl: &mut DrawList,
    theme: &Theme,
    r: Rect,
    value: f32,
    peaks: Option<(f32, f32)>,
    full: f32,
    grow: Grow,
) {
    let r = r.snapped();
    let inner = r.inset(1.0);
    let k = |v: f32| {
        if full > 0.0 && v.is_finite() {
            (v / full).clamp(-1.0, 1.0)
        } else {
            0.0
        }
    };
    dl.fill_rect(r, theme.surface);
    let fill = zone(theme, k(value));
    let marks = peaks.map_or(Vec::new(), |(lo, hi)| vec![lo, hi]);
    match grow {
        Grow::Up => {
            let half = (inner.h * 0.5).floor();
            let cy = inner.y + half;
            let off = (half * k(value)).round();
            dl.fill_rect(
                Rect::new(inner.x, cy - off.max(0.0), inner.w, off.abs()),
                fill,
            );
            for p in marks {
                let y = (cy - (half * k(p)).round() - 1.0).clamp(inner.y, inner.bottom() - 2.0);
                dl.fill_rect(Rect::new(inner.x, y, inner.w, 2.0), theme.text);
            }
            dl.hline(inner.x, inner.right(), cy, 1.0, theme.line);
        }
        Grow::Right => {
            let half = (inner.w * 0.5).floor();
            let cx = inner.x + half;
            let off = (half * k(value)).round();
            dl.fill_rect(
                Rect::new(cx + off.min(0.0), inner.y, off.abs(), inner.h),
                fill,
            );
            for p in marks {
                let x = (cx + (half * k(p)).round() - 1.0).clamp(inner.x, inner.right() - 2.0);
                dl.fill_rect(Rect::new(x, inner.y, 2.0, inner.h), theme.text);
            }
            dl.vline(cx, inner.y, inner.bottom(), 1.0, theme.line);
        }
    }
    dl.stroke_rect(r, 1.0, theme.line);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::Cmd;

    fn fill_of(dl: &DrawList) -> Rect {
        match dl.cmds()[1] {
            Cmd::Rect { rect, .. } => rect,
            _ => panic!("no fill"),
        }
    }

    #[test]
    fn bipolar_fill_grows_both_ways_from_the_centre_row() {
        // inner 1..101 high: half 50, centre row 51
        let r = Rect::new(0.0, 0.0, 10.0, 102.0);
        let mut dl = DrawList::new();
        bipolar_meter(&mut dl, &Theme::DARK, r, 0.5, None, 1.0, Grow::Up);
        assert_eq!(fill_of(&dl), Rect::new(1.0, 26.0, 8.0, 25.0));
        dl.clear();
        bipolar_meter(&mut dl, &Theme::DARK, r, -2.0, None, 1.0, Grow::Up);
        assert_eq!(fill_of(&dl), Rect::new(1.0, 51.0, 8.0, 50.0));
    }
}
