use std::ops::RangeInclusive;

use crate::geom::Rect;
use crate::input::Key;
use crate::ui::{Id, Ui};

const THUMB_W: f32 = 14.0;

pub fn value_at(track: Rect, x: f32, range: &RangeInclusive<f64>, step: f64) -> f64 {
    let (lo, hi) = (*range.start(), *range.end());
    let t = if track.w > 0.0 {
        ((x - track.x) / track.w).clamp(0.0, 1.0) as f64
    } else {
        0.0
    };
    snap(lo + t * (hi - lo), range, step)
}

fn snap(v: f64, range: &RangeInclusive<f64>, step: f64) -> f64 {
    let lo = *range.start();
    let v = if step > 0.0 {
        lo + ((v - lo) / step).round() * step
    } else {
        v
    };
    v.clamp(lo, *range.end())
}

pub fn slider(
    ui: &mut Ui,
    id: impl Into<Id>,
    r: Rect,
    value: &mut f64,
    range: RangeInclusive<f64>,
    step: f64,
) -> bool {
    let before = *value;
    let resp = ui.interact(id, r);
    // Inset by half the thumb so it never overhangs the rect.
    let track = r.inset_xy(THUMB_W * 0.5, 0.0);
    if resp.held {
        *value = value_at(track, ui.mouse().x, &range, step);
    }
    if resp.focused {
        let nudge = if step > 0.0 {
            step
        } else {
            (range.end() - range.start()) / 100.0
        };
        if ui.input.key(Key::Left) {
            *value = snap(*value - nudge, &range, step);
        }
        if ui.input.key(Key::Right) {
            *value = snap(*value + nudge, &range, step);
        }
    }
    let span = range.end() - range.start();
    let t = if span > 0.0 {
        ((*value - range.start()) / span) as f32
    } else {
        0.0
    };
    let x = (track.x + t * track.w).round();
    let th = &ui.theme;
    let (raised, fill, line, knob) = (
        th.raised,
        th.active,
        th.line,
        if resp.hovered || resp.held {
            th.text
        } else {
            th.text_dim
        },
    );
    let cy = r.center().y;
    let bar = Rect::new(r.x, cy - 3.0, r.w, 6.0);
    ui.dl.fill_rect(bar, raised);
    ui.dl.fill_rect(Rect::new(r.x, bar.y, x - r.x, bar.h), fill);
    ui.dl.stroke_rect(bar, 1.0, line);
    let thumb = Rect::new(x - THUMB_W * 0.5, r.y + r.h * 0.2, THUMB_W, r.h * 0.6);
    ui.dl.fill_rect(thumb, knob);
    ui.focus_ring(&resp, r);
    *value != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_maps_pointer_and_snaps_to_step() {
        let track = Rect::new(100.0, 0.0, 200.0, 20.0);
        assert_eq!(value_at(track, 50.0, &(0.0..=10.0), 0.5), 0.0);
        assert_eq!(value_at(track, 161.0, &(0.0..=10.0), 0.5), 3.0);
        assert_eq!(value_at(track, 999.0, &(-1.0..=1.0), 0.0), 1.0);
    }
}
