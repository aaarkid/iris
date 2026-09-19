use crate::geom::{Rect, Vec2};
use crate::text::{self, Align};
use crate::ui::{Id, Response, Ui};

fn draw_button(ui: &mut Ui, r: Rect, label: &str, on: bool, resp: &Response) {
    let t = &ui.theme;
    let bg = if on {
        t.active
    } else if resp.hovered {
        t.hover
    } else {
        t.raised
    };
    let (line, fg, size, pad) = (t.line, t.text, t.font_small, t.button_pad_x);
    ui.dl.fill_rect(r, bg);
    ui.dl.stroke_rect(r, 1.0, line);
    let m = ui.measure();
    let fitted = text::fit_text(m, label, size, r.w - 2.0 * pad).into_owned();
    let at = text::place(m, &fitted, size, r, Align::Center);
    ui.dl.text(at, &fitted, size, fg);
    ui.focus_ring(resp, r);
}

pub fn button(ui: &mut Ui, id: impl Into<Id>, r: Rect, label: &str) -> Response {
    let resp = ui.interact(id, r);
    draw_button(ui, r, label, false, &resp);
    resp
}

pub fn toggle(ui: &mut Ui, id: impl Into<Id>, r: Rect, label: &str, on: &mut bool) -> Response {
    let resp = ui.interact(id, r);
    if resp.clicked {
        *on = !*on;
    }
    draw_button(ui, r, label, *on, &resp);
    resp
}

pub fn close_button(ui: &mut Ui, id: impl Into<Id>, r: Rect) -> Response {
    let resp = ui.interact(id, r);
    let t = &ui.theme;
    let (bg, line, fg) = (
        if resp.hovered { t.hover } else { t.raised },
        t.line,
        t.text,
    );
    ui.dl.fill_rect(r, bg);
    ui.dl.stroke_rect(r, 1.0, line);
    let c = r.center();
    let k = (r.w * 0.22).round();
    ui.dl
        .line(c + Vec2::new(-k, -k), c + Vec2::new(k, k), 3.0, fg);
    ui.dl
        .line(c + Vec2::new(-k, k), c + Vec2::new(k, -k), 3.0, fg);
    ui.focus_ring(&resp, r);
    resp
}
