use super::edit::{cursor_at, draw_field, follow_cursor, Field, LineEdit};
use crate::geom::Rect;
use crate::input::Key;
use crate::ui::{Id, Ui};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextResponse {
    pub changed: bool,
    pub submitted: bool,
    pub editing: bool,
}

#[derive(Clone, Debug, Default)]
pub struct TextInput {
    pub edit: LineEdit,
    scroll: f32,
}

impl TextInput {
    pub fn new(text: &str) -> Self {
        Self {
            edit: LineEdit::new(text),
            scroll: 0.0,
        }
    }

    pub fn text(&self) -> &str {
        &self.edit.text
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        id: impl Into<Id>,
        r: Rect,
        placeholder: &str,
    ) -> TextResponse {
        let id = id.into();
        let th = ui.theme.clone();
        let size = th.font_small;
        let field = r.inset_xy(th.button_pad_x, 0.0);
        let resp = ui.interact(id, r);
        if resp.pressed {
            ui.start_edit(id);
            let x = ui.mouse().x - field.x + self.scroll;
            self.edit.cursor = cursor_at(ui.measure(), &self.edit.text, size, x);
            self.edit.all = false;
        } else if resp.focused && !ui.editing(id) {
            ui.start_edit(id);
        }
        let mut out = TextResponse::default();
        if ui.editing(id) {
            out.changed = ui.edit_keys(&mut self.edit);
            if ui.input.key(Key::Enter) {
                out.submitted = true;
                ui.stop_edit();
            }
            if ui.input.key(Key::Escape) {
                ui.stop_edit();
            }
        }
        out.editing = ui.editing(id);
        if !out.editing {
            self.edit.all = false;
        }
        self.scroll = follow_cursor(ui.measure(), &self.edit, size, field.w, self.scroll);

        let bg = if out.editing {
            th.surface
        } else if resp.hovered {
            th.hover
        } else {
            th.raised
        };
        let border = if out.editing { th.accent } else { th.line };
        let (dl, m) = ui.split();
        dl.fill_rect(r, bg);
        dl.stroke_rect(r, 1.0, border);
        let f = Field {
            edit: &self.edit,
            scroll: self.scroll,
            caret: out.editing,
            placeholder,
            size,
        };
        draw_field(dl, m, &th, field, &f);
        out
    }
}
