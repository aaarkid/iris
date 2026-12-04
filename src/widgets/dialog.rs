use super::button::{button, close_button};
use crate::geom::Rect;
use crate::input::Key;
use crate::layout::{self, PanelFrame};
use crate::text::{self, Align};
use crate::ui::{Id, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogResult {
    Confirm,
    Cancel,
}

#[derive(Clone, Debug, Default)]
pub struct Dialog {
    pub open: bool,
    armed: bool,
}

impl Dialog {
    // Enter confirms; Esc, the close control, or a click outside cancels.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        title: &str,
        lines: &[&str],
        confirm: &str,
        cancel: &str,
    ) -> Option<DialogResult> {
        if !self.open {
            return None;
        }
        let th = ui.theme.clone();
        let base = Id::from(title).0;
        let w = 640.0f32.min(area.w - 2.0 * th.margin);
        let body_h = lines.len() as f32 * th.row_h + th.gap * 3.0 + th.button_h;
        let h = (th.header_h + 2.0 * th.pad + body_h).min(area.h - 2.0 * th.margin);
        let frame = PanelFrame::new(area.centered(w, h), &th, true);

        ui.begin_modal();
        ui.begin_layer();
        ui.dl.fill_rect(area, th.scrim);
        {
            let (dl, m) = ui.split();
            frame.draw(dl, &th, m, title);
            for (i, line) in lines.iter().enumerate() {
                let r = Rect::new(
                    frame.body.x,
                    frame.body.y + i as f32 * th.row_h,
                    frame.body.w,
                    th.row_h,
                );
                let line = text::fit_text(m, line, th.font_small, r.w);
                let at = text::place(m, &line, th.font_small, r, Align::Start);
                dl.text(at, &line, th.font_small, th.text_dim);
            }
        }
        let mut out = None;
        if close_button(ui, base ^ 1, frame.close.unwrap_or_default()).clicked {
            out = Some(DialogResult::Cancel);
        }
        let row = frame.body.split_bottom(th.button_h).0;
        let widths = [
            layout::button_width(ui.measure(), &th, confirm),
            layout::button_width(ui.measure(), &th, cancel),
        ];
        let cells = layout::row_from_right(row, &widths, th.gap);
        if button(ui, base ^ 2, cells[0], confirm).clicked || ui.input.key(Key::Enter) {
            out = Some(DialogResult::Confirm);
        }
        if button(ui, base ^ 3, cells[1], cancel).clicked || ui.input.key(Key::Escape) {
            out = Some(DialogResult::Cancel);
        }
        if self.armed && ui.input.pressed && !frame.rect.contains(ui.mouse()) {
            out = Some(DialogResult::Cancel);
        }
        ui.end_layer();
        ui.end_modal();
        self.armed = out.is_none();
        if out.is_some() {
            self.open = false;
        }
        out
    }
}
