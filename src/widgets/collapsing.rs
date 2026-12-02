use crate::geom::Rect;
use crate::text::{self, Align};
use crate::ui::{Id, Response, Ui};

pub fn collapsing(
    ui: &mut Ui,
    id: impl Into<Id>,
    r: Rect,
    label: &str,
    open: &mut bool,
) -> Response {
    let resp = ui.interact(id, r);
    if resp.clicked {
        *open = !*open;
    }
    let th = ui.theme.clone();
    let (dl, m) = ui.split();
    if resp.hovered {
        dl.fill_rect(r, th.row_hover);
    }
    dl.hline(r.x, r.right(), r.bottom() - 1.0, 1.0, th.line);
    let title = format!("{} {label}", if *open { "-" } else { "+" });
    let cell = r.inset_xy(th.gap, 0.0);
    let title = text::fit_text(m, &title, th.font, cell.w);
    let at = text::place(m, &title, th.font, cell, Align::Start);
    dl.text(at, &title, th.font, th.text);
    ui.focus_ring(&resp, r);
    resp
}
