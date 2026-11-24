use super::button::close_button;
use crate::geom::Rect;
use crate::input::Key;
use crate::layout::PanelFrame;
use crate::text::{self, Align};
use crate::ui::{Id, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerEvent {
    Chosen(usize),
    Closed,
}

pub fn matches(query: &str, item: &str) -> bool {
    let item = item.to_lowercase();
    query
        .split_whitespace()
        .all(|t| item.contains(&t.to_lowercase()))
}

pub fn filter(query: &str, items: &[&str]) -> Vec<usize> {
    (0..items.len())
        .filter(|&i| matches(query, items[i]))
        .collect()
}

#[derive(Clone, Debug, Default)]
pub struct Picker {
    pub open: bool,
    pub query: String,
    pub selected: usize,
    pub scroll: usize,
    armed: bool,
}

impl Picker {
    pub fn open(&mut self) {
        *self = Picker {
            open: true,
            ..Picker::default()
        };
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        title: &str,
        items: &[&str],
    ) -> Option<PickerEvent> {
        if !self.open {
            return None;
        }
        ui.begin_modal();
        let ev = self.run(ui, area, title, items);
        ui.end_modal();
        self.armed = true;
        if ev.is_some() {
            self.open = false;
        }
        ev
    }

    fn run(&mut self, ui: &mut Ui, area: Rect, title: &str, items: &[&str]) -> Option<PickerEvent> {
        let th = ui.theme.clone();
        let w = (area.w * 0.4)
            .clamp(456.0, 640.0)
            .min(area.w - 2.0 * th.margin);
        let h = (area.h * 0.75).min(area.h - 2.0 * th.margin);
        let frame = PanelFrame::new(area.centered(w, h), &th, true);
        let (query_box, rest) = frame.body.split_top(th.button_h);
        let list = rest.split_top(th.gap).1;
        let visible = ((list.h / th.row_h).floor() as usize).max(1);

        let input = ui.input.clone();
        let before = self.query.len();
        self.query.extend(input.chars.iter());
        if input.key(Key::Backspace) {
            self.query.pop();
        }
        if self.query.len() != before {
            self.selected = 0;
            self.scroll = 0;
        }
        let hits = filter(&self.query, items);
        let last = hits.len().saturating_sub(1);
        let moved = [Key::Up, Key::Down, Key::Home, Key::End]
            .iter()
            .any(|k| input.key(*k));
        if input.key(Key::Down) {
            self.selected = (self.selected + 1).min(last);
        }
        if input.key(Key::Up) {
            self.selected = self.selected.saturating_sub(1);
        }
        if input.key(Key::Home) {
            self.selected = 0;
        }
        if input.key(Key::End) {
            self.selected = last;
        }
        self.selected = self.selected.min(last);
        if moved {
            self.scroll = self.scroll.min(self.selected);
            self.scroll = self.scroll.max((self.selected + 1).saturating_sub(visible));
        }
        if input.wheel != 0.0 && list.contains(input.mouse) {
            let rows = (input.wheel * 2.0) as i64;
            self.scroll = (self.scroll as i64 - rows).max(0) as usize;
        }
        self.scroll = self.scroll.min(hits.len().saturating_sub(visible));

        let mut ev = None;
        if input.key(Key::Enter) {
            ev = hits.get(self.selected).map(|&i| PickerEvent::Chosen(i));
        }
        // The opening click can share the first frame.
        let outside = self.armed && input.pressed && !frame.rect.contains(input.mouse);
        if input.key(Key::Escape) || outside {
            ev = Some(PickerEvent::Closed);
        }

        let (dl, m) = ui.split();
        dl.fill_rect(area, th.scrim);
        frame.draw(dl, &th, m, title);
        dl.fill_rect(query_box, th.raised);
        dl.stroke_rect(query_box, 1.0, th.line);
        let field = query_box.inset_xy(th.button_pad_x, 0.0);
        let count = format!("{}/{}", hits.len(), items.len());
        let count_w = m.width(&count, th.font_small);
        let at = text::place(m, &count, th.font_small, field, Align::End);
        dl.text(at, &count, th.font_small, th.text_dim);
        let room = field.w - count_w - th.gap;
        let (shown, color) = if self.query.is_empty() {
            ("Filter".to_owned(), th.text_dim)
        } else {
            (
                text::fit_text(m, &self.query, th.font, room).into_owned(),
                th.text,
            )
        };
        let at = text::place(m, &shown, th.font, field, Align::Start);
        dl.text(at, &shown, th.font, color);
        let caret_x = if self.query.is_empty() {
            field.x
        } else {
            at.x + m.width(&shown, th.font) + 2.0
        };
        dl.vline(caret_x, field.y + 12.0, field.bottom() - 12.0, 2.0, th.text);

        let base = Id::from(title).0;
        if close_button(ui, base ^ 1, frame.close.unwrap_or_default()).clicked {
            ev = Some(PickerEvent::Closed);
        }
        for (row, &item) in hits.iter().enumerate().skip(self.scroll).take(visible) {
            let r = Rect::new(
                list.x,
                list.y + (row - self.scroll) as f32 * th.row_h,
                list.w,
                th.row_h,
            );
            let resp = ui.interact(base.wrapping_add(2 + item as u64), r);
            if resp.clicked {
                ev = Some(PickerEvent::Chosen(item));
            }
            let bg = if row == self.selected {
                Some(th.active)
            } else {
                resp.hovered.then_some(th.row_hover)
            };
            let (dl, m) = ui.split();
            if let Some(bg) = bg {
                dl.fill_rect(Rect::new(r.x + 4.0, r.y, r.w - 8.0, r.h), bg);
            }
            let cell = r.inset_xy(th.button_pad_x, 0.0);
            let label = text::fit_text(m, items[item], th.font_small, cell.w);
            let at = text::place(m, &label, th.font_small, cell, Align::Start);
            dl.text(at, &label, th.font_small, th.text);
        }
        ev
    }
}
