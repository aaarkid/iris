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
    let fill = match k(value) {
        x if x >= 1.0 => theme.alarm,
        x if x >= 0.8 => theme.warn,
        _ => theme.ok,
    };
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
