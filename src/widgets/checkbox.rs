use crate::geom::{Rect, Vec2};
use crate::text::{self, Align};
use crate::ui::{Id, Response, Ui};

pub fn checkbox(ui: &mut Ui, id: impl Into<Id>, r: Rect, label: &str, on: &mut bool) -> Response {
    let resp = ui.interact(id, r);
    if resp.clicked {
        *on = !*on;
    }
    let th = ui.theme.clone();
    let side = (r.h * 0.6).round().min(28.0);
    let b = Rect::new(r.x, (r.y + (r.h - side) * 0.5).round(), side, side);
    let bg = if *on {
        th.active
    } else if resp.hovered {
        th.hover
    } else {
        th.raised
    };
    let (dl, m) = ui.split();
    dl.fill_rect(b, bg);
    dl.stroke_rect(b, 1.0, th.line);
    if *on {
        let k = (side * 0.28).round();
        let c = b.center();
        dl.line(c + Vec2::new(-k, -k), c + Vec2::new(k, k), 2.0, th.text);
        dl.line(c + Vec2::new(-k, k), c + Vec2::new(k, -k), 2.0, th.text);
    }
    let cell = Rect::new(
        b.right() + th.gap * 1.5,
        r.y,
        r.right() - b.right() - th.gap * 1.5,
        r.h,
    );
    let label = text::fit_text(m, label, th.font_small, cell.w);
    let at = text::place(m, &label, th.font_small, cell, Align::Start);
    dl.text(at, &label, th.font_small, th.text);
    ui.focus_ring(&resp, r);
    resp
}
