use crate::geom::Rect;
use crate::input::Key;
use crate::layout::{self, Size};
use crate::text::{self, Align};
use crate::ui::{Id, Ui};

pub fn segmented(
    ui: &mut Ui,
    id: impl Into<Id>,
    r: Rect,
    labels: &[&str],
    selected: &mut usize,
) -> bool {
    if labels.is_empty() {
        return false;
    }
    let before = *selected;
    let base = id.into().0;
    let cells = layout::row(r, &vec![Size::Fill(1.0); labels.len()], 0.0);
    for (i, (cell, label)) in cells.iter().zip(labels).enumerate() {
        let resp = ui.interact(base.wrapping_add(i as u64 + 1), *cell);
        if resp.clicked {
            *selected = i;
        }
        if resp.focused && ui.input.key(Key::Left) {
            *selected = selected.saturating_sub(1);
        }
        if resp.focused && ui.input.key(Key::Right) {
            *selected = (*selected + 1).min(labels.len() - 1);
        }
        let t = &ui.theme;
        let on = i == *selected;
        let bg = match (on, resp.hovered) {
            (true, _) => t.active,
            (false, true) => t.hover,
            _ => t.raised,
        };
        let fg = if on { t.text } else { t.text_dim };
        let (line, size, pad) = (t.line, t.font_small, t.button_pad_x);
        ui.dl.fill_rect(*cell, bg);
        if i > 0 {
            ui.dl.vline(cell.x, cell.y, cell.bottom(), 1.0, line);
        }
        let m = ui.measure();
        let fitted = text::fit_text(m, label, size, cell.w - 2.0 * pad).into_owned();
        let at = text::place(m, &fitted, size, *cell, Align::Center);
        ui.dl.text(at, &fitted, size, fg);
        ui.focus_ring(&resp, *cell);
    }
    let line = ui.theme.line;
    ui.dl.stroke_rect(r, 1.0, line);
    *selected != before
}
