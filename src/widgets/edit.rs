use crate::color::Color;
use crate::draw::DrawList;
use crate::geom::{Rect, Vec2};
use crate::input::{Input, Key};
use crate::text::TextMeasure;
use crate::theme::Theme;

// `cursor` counts chars; `all` means everything is selected and the next edit replaces it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineEdit {
    pub text: String,
    pub cursor: usize,
    pub all: bool,
}

impl LineEdit {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            cursor: text.chars().count(),
            all: false,
        }
    }

    pub fn len(&self) -> usize {
        self.text.chars().count()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    fn byte(&self, ci: usize) -> usize {
        self.text
            .char_indices()
            .nth(ci)
            .map_or(self.text.len(), |(b, _)| b)
    }

    fn take_all(&mut self) -> bool {
        let was = self.all;
        if was {
            self.text.clear();
            self.cursor = 0;
            self.all = false;
        }
        was
    }

    pub fn insert(&mut self, s: &str) {
        self.take_all();
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        let at = self.byte(self.cursor);
        self.text.insert_str(at, &s);
        self.cursor += s.chars().count();
    }

    pub fn backspace(&mut self) {
        if !self.take_all() && self.cursor > 0 {
            let at = self.byte(self.cursor - 1);
            self.text.remove(at);
            self.cursor -= 1;
        }
    }

    pub fn delete(&mut self) {
        if !self.take_all() && self.cursor < self.len() {
            let at = self.byte(self.cursor);
            self.text.remove(at);
        }
    }

    pub fn kill_to_end(&mut self) {
        let at = self.byte(self.cursor);
        self.text.truncate(at);
        self.all = false;
    }

    fn move_to(&mut self, ci: usize) {
        self.cursor = ci.min(self.len());
        self.all = false;
    }

    // Ctrl+A/C/V/K, cursor keys, Backspace/Delete, then typed chars; returns true if the text changed.
    pub fn apply(&mut self, input: &Input, clipboard: &mut String) -> bool {
        let before = self.text.clone();
        if input.shortcut('a') {
            self.all = true;
            self.cursor = self.len();
        }
        if input.shortcut('c') {
            clipboard.clone_from(&self.text);
        }
        if input.shortcut('v') {
            let paste = input.clipboard.clone().unwrap_or_else(|| clipboard.clone());
            self.insert(paste.lines().next().unwrap_or(""));
        }
        if input.shortcut('k') {
            self.kill_to_end();
        }
        for k in &input.keys {
            match k {
                Key::Left => self.move_to(if self.all {
                    0
                } else {
                    self.cursor.saturating_sub(1)
                }),
                Key::Right => self.move_to(self.cursor + 1),
                Key::Home => self.move_to(0),
                Key::End => self.move_to(self.len()),
                Key::Backspace => self.backspace(),
                Key::Delete => self.delete(),
                _ => {}
            }
        }
        if !input.chars.is_empty() {
            self.insert(&input.chars.iter().collect::<String>());
        }
        self.text != before
    }
}

fn prefix_w(m: &dyn TextMeasure, text: &str, size: f32, chars: usize) -> f32 {
    let end = text
        .char_indices()
        .nth(chars)
        .map_or(text.len(), |(b, _)| b);
    m.width(&text[..end], size)
}

// Char index whose left edge is nearest to `x`, measured from the text start.
pub fn cursor_at(m: &dyn TextMeasure, text: &str, size: f32, x: f32) -> usize {
    let n = text.chars().count();
    (0..=n)
        .min_by(|&a, &b| {
            let da = (prefix_w(m, text, size, a) - x).abs();
            let db = (prefix_w(m, text, size, b) - x).abs();
            da.total_cmp(&db)
        })
        .unwrap_or(0)
}

// Keeps the cursor inside the field with a 2 px margin; returns the new horizontal scroll.
pub fn follow_cursor(
    m: &dyn TextMeasure,
    edit: &LineEdit,
    size: f32,
    width: f32,
    scroll: f32,
) -> f32 {
    let cx = prefix_w(m, &edit.text, size, edit.cursor);
    let total = m.width(&edit.text, size);
    let mut s = scroll;
    if cx - s > width - 2.0 {
        s = cx - width + 2.0;
    }
    if cx < s {
        s = cx;
    }
    s.clamp(0.0, (total - width + 2.0).max(0.0))
}

pub struct Field<'a> {
    pub edit: &'a LineEdit,
    pub scroll: f32,
    pub caret: bool,
    pub placeholder: &'a str,
    pub size: f32,
}

// Draws only the chars that fit, since text can be culled but not cut at the clip edge.
pub fn draw_field(dl: &mut DrawList, m: &dyn TextMeasure, th: &Theme, r: Rect, f: &Field) {
    let baseline = (r.y + (r.h + f.size * crate::text::BASELINE) * 0.5).round();
    if f.edit.is_empty() && !f.caret {
        dl.text(Vec2::new(r.x, baseline), f.placeholder, f.size, th.text_dim);
        return;
    }
    let text = &f.edit.text;
    let n = f.edit.len();
    let first = (0..=n)
        .find(|&i| prefix_w(m, text, f.size, i) >= f.scroll - 0.5)
        .unwrap_or(n);
    let x0 = prefix_w(m, text, f.size, first) - f.scroll;
    let last = (first..=n)
        .take_while(|&i| prefix_w(m, text, f.size, i) - f.scroll <= r.w + 0.5)
        .last()
        .unwrap_or(first);
    let start = text
        .char_indices()
        .nth(first)
        .map_or(text.len(), |(b, _)| b);
    let end = text.char_indices().nth(last).map_or(text.len(), |(b, _)| b);
    let shown = &text[start..end];
    if f.edit.all && !shown.is_empty() {
        let w = m.width(shown, f.size);
        let sel = Rect::new(r.x + x0, r.y + 6.0, w, r.h - 12.0);
        dl.fill_rect(sel, th.active);
    }
    dl.text(Vec2::new(r.x + x0, baseline), shown, f.size, th.text);
    if f.caret {
        let cx = r.x + prefix_w(m, text, f.size, f.edit.cursor) - f.scroll;
        let color: Color = th.text;
        dl.vline(cx, r.y + 8.0, r.bottom() - 8.0, 2.0, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_edit_moves_deletes_selects_and_pastes() {
        let mut e = LineEdit::new("hello");
        let mut clip = String::new();
        let keys = |keys: Vec<Key>, chars: &str, ctrl: bool| Input {
            keys,
            chars: chars.chars().collect(),
            ctrl,
            ..Input::default()
        };
        e.apply(
            &keys(vec![Key::Left, Key::Left, Key::Backspace], "p", false),
            &mut clip,
        );
        assert_eq!((e.text.as_str(), e.cursor), ("heplo", 3));
        e.apply(
            &keys(vec![Key::Home, Key::Delete, Key::Right], "", false),
            &mut clip,
        );
        e.apply(&keys(vec![Key::Char('k')], "", true), &mut clip);
        assert_eq!(e.text, "e");
        e.apply(
            &keys(vec![Key::Char('a'), Key::Char('c')], "", true),
            &mut clip,
        );
        e.apply(&keys(vec![], "xy", false), &mut clip);
        assert_eq!((e.text.as_str(), clip.as_str()), ("xy", "e"));
        e.apply(&keys(vec![Key::Home], "", false), &mut clip);
        e.apply(&keys(vec![Key::Char('v')], "", true), &mut clip);
        assert_eq!((e.text.as_str(), e.cursor), ("exy", 1));
    }
}
