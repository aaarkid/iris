use crate::draw::DrawList;
use crate::geom::{Rect, Vec2};
use crate::input::{Input, Key};
use crate::text::TextMeasure;
use crate::theme::Theme;
use crate::widgets::edit::LineEdit;
use crate::widgets::tooltip;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Id(pub u64);

impl From<&str> for Id {
    fn from(s: &str) -> Self {
        // FNV-1a
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
        Id(h)
    }
}

impl From<u64> for Id {
    fn from(v: u64) -> Self {
        Id(v)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Response {
    pub hovered: bool,
    pub pressed: bool,
    pub held: bool,
    pub clicked: bool,
    pub focused: bool,
}

pub struct Ui {
    pub dl: DrawList,
    overlay: DrawList,
    layer: u32,
    popups: Vec<Rect>,
    popups_prev: Vec<Rect>,
    in_popup: u32,
    pub theme: Theme,
    pub input: Input,
    measure: Box<dyn TextMeasure>,
    active: Option<Id>,
    focus: Option<Id>,
    focus_visible: bool,
    order: Vec<Id>,
    prev_order: Vec<Id>,
    tip: Option<String>,
    tip_next: Option<String>,
    tip_s: f32,
    modal: bool,
    modal_prev: bool,
    in_modal: bool,
    pub clipboard: String,
    copied: bool,
    edit: Option<Id>,
    edit_claimed: bool,
    pub edit_buf: LineEdit,
    prev_mouse: Vec2,
    press_pos: Vec2,
}

impl Ui {
    pub fn new(theme: Theme, measure: impl TextMeasure + 'static) -> Self {
        Self {
            dl: DrawList::new(),
            overlay: DrawList::new(),
            layer: 0,
            popups: Vec::new(),
            popups_prev: Vec::new(),
            in_popup: 0,
            theme,
            input: Input::default(),
            measure: Box::new(measure),
            active: None,
            focus: None,
            focus_visible: false,
            order: Vec::new(),
            prev_order: Vec::new(),
            tip: None,
            tip_next: None,
            tip_s: 0.0,
            modal: false,
            modal_prev: false,
            in_modal: false,
            clipboard: String::new(),
            copied: false,
            edit: None,
            edit_claimed: false,
            edit_buf: LineEdit::default(),
            prev_mouse: Vec2::ZERO,
            press_pos: Vec2::ZERO,
        }
    }

    pub fn measure(&self) -> &dyn TextMeasure {
        self.measure.as_ref()
    }

    pub fn split(&mut self) -> (&mut DrawList, &dyn TextMeasure) {
        (&mut self.dl, self.measure.as_ref())
    }

    pub fn focused(&self) -> Option<Id> {
        self.focus.filter(|_| self.focus_visible)
    }

    pub fn begin(&mut self, input: Input) {
        self.dl.clear();
        self.overlay.clear();
        self.layer = 0;
        self.in_popup = 0;
        self.popups_prev = std::mem::take(&mut self.popups);
        self.prev_mouse = self.input.mouse;
        self.input = input;
        self.edit_claimed = false;
        if self.input.pressed {
            self.press_pos = self.input.mouse;
        }
        if self.input.pressed {
            self.focus = None;
            self.focus_visible = false;
        }
        if self.input.key(Key::Tab) {
            self.edit = None;
            self.focus = step_focus(&self.prev_order, self.focus, self.input.shift);
            self.focus_visible = self.focus.is_some();
        }
        self.order.clear();
        self.modal_prev = std::mem::take(&mut self.modal);
        self.tip_next = None;
    }

    pub fn end(&mut self) -> &DrawList {
        if !self.input.down || self.input.released {
            self.active = None;
        }
        if self.input.pressed && !self.edit_claimed {
            self.edit = None;
        }
        if self.focus.is_some_and(|f| !self.order.contains(&f)) {
            self.focus = None;
        }
        std::mem::swap(&mut self.order, &mut self.prev_order);
        let mut top = std::mem::take(&mut self.overlay);
        self.dl.append(&mut top);
        self.overlay = top;
        if self.tip_next == self.tip {
            self.tip_s += self.input.dt;
        } else {
            self.tip = self.tip_next.take();
            self.tip_s = 0.0;
        }
        if let Some(t) = self
            .tip
            .clone()
            .filter(|_| self.tip_s >= self.theme.tip_delay)
        {
            tooltip::draw(self, &t);
        }
        &self.dl
    }

    pub fn live(&self) -> bool {
        !self.modal_prev || self.in_modal
    }

    // Popups open last frame shadow everything outside a popup layer.
    pub fn hovered(&self, r: Rect) -> bool {
        let m = self.input.mouse;
        let shadowed = self.in_popup == 0 && self.popups_prev.iter().any(|p| p.contains(m));
        let clipped = self.dl.clip().is_some_and(|c| !c.contains(m));
        self.live() && !shadowed && !clipped && r.contains(m)
    }

    // Widgets drawn between begin_layer and end_layer land above everything drawn in the base layer.
    pub fn begin_layer(&mut self) {
        if self.layer == 0 {
            std::mem::swap(&mut self.dl, &mut self.overlay);
        }
        self.layer += 1;
    }

    pub fn end_layer(&mut self) {
        self.layer = self.layer.saturating_sub(1);
        if self.layer == 0 {
            std::mem::swap(&mut self.dl, &mut self.overlay);
        }
    }

    pub fn begin_popup(&mut self, r: Rect) {
        self.popups.push(r);
        self.in_popup += 1;
        self.begin_layer();
    }

    pub fn end_popup(&mut self) {
        self.in_popup = self.in_popup.saturating_sub(1);
        self.end_layer();
    }

    pub fn begin_modal(&mut self) {
        self.modal = true;
        self.in_modal = true;
    }

    pub fn end_modal(&mut self) {
        self.in_modal = false;
    }

    pub fn mouse(&self) -> Vec2 {
        self.input.mouse
    }

    pub fn mouse_delta(&self) -> Vec2 {
        self.input.mouse - self.prev_mouse
    }

    pub fn drag_distance(&self) -> f32 {
        (self.input.mouse - self.press_pos).length()
    }

    pub fn editing(&self, id: impl Into<Id>) -> bool {
        self.edit == Some(id.into())
    }

    // A press that no text widget claims this frame ends editing in `end`.
    pub fn start_edit(&mut self, id: impl Into<Id>) {
        self.edit = Some(id.into());
        self.edit_claimed = true;
    }

    pub fn keep_edit(&mut self) {
        self.edit_claimed = true;
    }

    pub fn stop_edit(&mut self) {
        self.edit = None;
    }

    pub fn edit_keys(&mut self, edit: &mut LineEdit) -> bool {
        let before = self.clipboard.clone();
        let changed = edit.apply(&self.input, &mut self.clipboard);
        self.copied |= self.clipboard != before || self.input.shortcut('c');
        changed
    }

    pub fn edit_buf_keys(&mut self) -> bool {
        let mut buf = std::mem::take(&mut self.edit_buf);
        let changed = self.edit_keys(&mut buf);
        self.edit_buf = buf;
        changed
    }

    // Text copied this frame, for the host to put on the system clipboard.
    pub fn take_copied(&mut self) -> Option<String> {
        std::mem::take(&mut self.copied).then(|| self.clipboard.clone())
    }

    pub fn interact(&mut self, id: impl Into<Id>, r: Rect) -> Response {
        let id = id.into();
        self.order.push(id);
        let hovered = self.hovered(r) && self.active.is_none_or(|a| a == id);
        let pressed = hovered && self.input.pressed;
        if pressed {
            self.active = Some(id);
        }
        let held = self.active == Some(id) && self.input.down;
        let focused = self.focus == Some(id) && self.focus_visible;
        let released_here = self.active == Some(id) && self.input.released && hovered;
        let key_hit =
            focused && self.live() && (self.input.key(Key::Enter) || self.input.key(Key::Space));
        Response {
            hovered,
            pressed,
            held,
            clicked: released_here || key_hit,
            focused,
        }
    }

    pub fn tip(&mut self, resp: &Response, text: &str) {
        if resp.hovered && !resp.held {
            self.tip_next = Some(text.to_owned());
        }
    }

    pub fn focus_ring(&mut self, resp: &Response, r: Rect) {
        if resp.focused {
            let ring = Rect::new(r.x - 5.0, r.y - 5.0, r.w + 10.0, r.h + 10.0);
            self.dl.stroke_rect(ring, 2.0, self.theme.text);
        }
    }
}

fn step_focus(order: &[Id], cur: Option<Id>, back: bool) -> Option<Id> {
    let pos = cur.and_then(|c| order.iter().position(|&o| o == c));
    match (pos, back) {
        (None, false) => order.first().copied(),
        (None, true) => order.last().copied(),
        (Some(i), false) => order.get(i + 1).copied(),
        (Some(i), true) => i.checked_sub(1).map(|j| order[j]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::MonoMeasure;

    fn frame(ui: &mut Ui, input: Input, r: Rect) -> Response {
        ui.begin(input);
        let resp = ui.interact("ok", r);
        ui.end();
        resp
    }

    #[test]
    fn click_needs_press_and_release_and_tab_focus_activates() {
        let mut ui = Ui::new(Theme::DARK, MonoMeasure::default());
        let r = Rect::new(10.0, 10.0, 100.0, 50.0);
        let at = |mouse, pressed, down, released| Input {
            mouse,
            pressed,
            down,
            released,
            ..Input::default()
        };
        let inside = Vec2::new(20.0, 20.0);
        assert!(frame(&mut ui, at(inside, true, true, false), r).held);
        assert!(frame(&mut ui, at(inside, false, false, true), r).clicked);
        let tab = Input {
            keys: vec![Key::Tab],
            ..Input::default()
        };
        assert!(frame(&mut ui, tab, r).focused);
        let enter = Input {
            keys: vec![Key::Enter],
            ..Input::default()
        };
        assert!(frame(&mut ui, enter, r).clicked);
        assert!(!frame(&mut ui, at(inside, true, true, false), r).focused);
    }

    #[test]
    fn popup_layer_draws_last_and_shadows_widgets_below() {
        let mut ui = Ui::new(Theme::DARK, MonoMeasure::default());
        let popup = Rect::new(0.0, 0.0, 50.0, 50.0);
        let under = Rect::new(0.0, 0.0, 200.0, 200.0);
        let at = |x: f32| Input {
            mouse: Vec2::new(x, 10.0),
            ..Input::default()
        };
        ui.begin(at(10.0));
        ui.begin_popup(popup);
        ui.dl.fill_rect(popup, Theme::DARK.text);
        ui.end_popup();
        ui.dl.fill_rect(under, Theme::DARK.panel);
        let last = ui.end().cmds().last().cloned();
        assert!(matches!(last, Some(crate::draw::Cmd::Rect { rect, .. }) if rect == popup));
        ui.begin(at(10.0));
        ui.begin_popup(popup);
        ui.end_popup();
        assert!(!ui.interact("under", under).hovered);
        ui.end();
        ui.begin(at(100.0));
        assert!(ui.interact("under", under).hovered);
    }
}
