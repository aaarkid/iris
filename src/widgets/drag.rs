use super::edit::{cursor_at, draw_field, Field, LineEdit};
use crate::geom::Rect;
use crate::input::Key;
use crate::text::{self, Align};
use crate::ui::{Id, Ui};

const CLICK_SLOP: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragOpts {
    pub speed: f64,
    pub min: f64,
    pub max: f64,
    pub precision: usize,
}

impl Default for DragOpts {
    fn default() -> Self {
        Self {
            speed: 0.01,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            precision: 2,
        }
    }
}

impl DragOpts {
    pub fn clamp(&self, v: f64) -> f64 {
        let p = 10f64.powi(self.precision as i32);
        ((v * p).round() / p).clamp(self.min, self.max)
    }

    // Shift drags ten times finer.
    pub fn step(&self, v: f64, dx: f32, fine: bool) -> f64 {
        let k = if fine { 0.1 } else { 1.0 };
        self.clamp(v + f64::from(dx) * self.speed * k)
    }

    fn text(&self, v: f64) -> String {
        format!("{:.*}", self.precision, v)
    }
}

pub fn drag_value(
    ui: &mut Ui,
    id: impl Into<Id>,
    r: Rect,
    value: &mut f64,
    opts: DragOpts,
) -> bool {
    let id = id.into();
    let th = ui.theme.clone();
    let before = *value;
    let resp = ui.interact(id, r);
    let field = r.inset_xy(th.button_pad_x, 0.0);

    if ui.editing(id) {
        if resp.pressed {
            ui.start_edit(id);
            let x = ui.mouse().x - field.x;
            ui.edit_buf.cursor = cursor_at(ui.measure(), &ui.edit_buf.text, th.font_small, x);
            ui.edit_buf.all = false;
        }
        ui.edit_buf_keys();
        if ui.input.key(Key::Enter) || (ui.input.pressed && !resp.hovered) {
            if let Ok(v) = ui.edit_buf.text.trim().parse::<f64>() {
                *value = opts.clamp(v);
            }
            ui.stop_edit();
        }
        if ui.input.key(Key::Escape) {
            ui.stop_edit();
        }
    } else {
        if resp.held && ui.drag_distance() > CLICK_SLOP {
            *value = opts.step(*value, ui.mouse_delta().x, ui.input.shift);
        }
        if resp.focused {
            let px = if ui.input.key(Key::Left) {
                -10.0
            } else if ui.input.key(Key::Right) {
                10.0
            } else {
                0.0
            };
            if px != 0.0 {
                *value = opts.step(*value, px, ui.input.shift);
            }
        }
        if resp.clicked && (resp.focused || ui.drag_distance() <= CLICK_SLOP) {
            ui.start_edit(id);
            ui.edit_buf = LineEdit::new(&opts.text(*value));
            ui.edit_buf.all = true;
        }
    }

    let editing = ui.editing(id);
    let buf = ui.edit_buf.clone();
    let bg = if editing {
        th.surface
    } else if resp.held || resp.hovered {
        th.hover
    } else {
        th.raised
    };
    let (dl, m) = ui.split();
    dl.fill_rect(r, bg);
    if !editing && opts.min.is_finite() && opts.max.is_finite() && opts.max > opts.min {
        let k = ((*value - opts.min) / (opts.max - opts.min)).clamp(0.0, 1.0) as f32;
        dl.fill_rect(
            Rect::new(r.x, r.y, (r.w * k).round(), r.h),
            th.active.with_alpha(0.45),
        );
    }
    dl.stroke_rect(r, 1.0, if editing { th.accent } else { th.line });
    if editing {
        let f = Field {
            edit: &buf,
            scroll: 0.0,
            caret: true,
            placeholder: "",
            size: th.font_small,
        };
        draw_field(dl, m, &th, field, &f);
    } else {
        let s = opts.text(*value);
        let at = text::place(m, &s, th.font_small, r, Align::Center);
        dl.text(at, &s, th.font_small, th.text);
        ui.focus_ring(&resp, r);
    }
    *value != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_steps_scale_round_and_clamp() {
        let o = DragOpts {
            speed: 0.5,
            min: 0.0,
            max: 10.0,
            precision: 1,
        };
        assert_eq!(o.step(2.0, 4.0, false), 4.0);
        assert_eq!(o.step(2.0, 3.0, true), 2.2);
        assert_eq!(
            (o.step(9.0, 50.0, false), o.step(1.0, -50.0, false)),
            (10.0, 0.0)
        );
        assert_eq!(o.clamp(2.468), 2.5);
    }
}
