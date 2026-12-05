use crate::geom::Rect;
use crate::ui::{Id, Ui};

pub const BAR: f32 = 12.0;
const MIN_THUMB: f32 = 28.0;

// Thumb size follows the visible share of the content; its travel maps to the scroll range.
pub fn thumb(track: Rect, view_h: f32, content_h: f32, offset: f32) -> Rect {
    let h = (track.h * view_h / content_h.max(1.0)).clamp(MIN_THUMB.min(track.h), track.h);
    let max = (content_h - view_h).max(0.0);
    let k = if max > 0.0 {
        (offset / max).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Rect::new(track.x, track.y + (track.h - h) * k, track.w, h)
}

#[derive(Clone, Debug, Default)]
pub struct ScrollArea {
    pub offset: f32,
    content: f32,
    view_h: f32,
    drag: Option<(f32, f32)>,
}

impl ScrollArea {
    pub fn max_offset(&self) -> f32 {
        (self.content - self.view_h).max(0.0)
    }

    pub fn at_bottom(&self) -> bool {
        self.offset >= self.max_offset() - 0.5
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    pub fn scroll_to_bottom(&mut self) {
        self.offset = f32::INFINITY;
    }

    // Returns the viewport and pushes it as the clip; content row y is `view.y - offset + row_y`. Pair with `end`.
    pub fn begin(&mut self, ui: &mut Ui, id: impl Into<Id>, r: Rect, content_h: f32) -> Rect {
        let r = r.snapped();
        let bar = content_h > r.h;
        let (track, view) = if bar {
            r.split_right(BAR)
        } else {
            (Rect::default(), r)
        };
        self.content = content_h;
        self.view_h = view.h;
        if ui.input.wheel != 0.0 && ui.hovered(r) {
            self.offset -= ui.input.wheel * ui.theme.row_h * 3.0;
        }
        self.offset = self.offset.clamp(0.0, self.max_offset());
        if bar {
            let resp = ui.interact(id, track);
            let t = thumb(track, view.h, content_h, self.offset);
            if resp.pressed {
                if t.contains(ui.mouse()) {
                    self.drag = Some((ui.mouse().y, self.offset));
                } else {
                    let page = if ui.mouse().y < t.y { -view.h } else { view.h };
                    self.offset = (self.offset + page).clamp(0.0, self.max_offset());
                }
            }
            if !resp.held {
                self.drag = None;
            }
            if let Some((y0, o0)) = self.drag {
                let travel = (track.h - t.h).max(1.0);
                let dy = ui.mouse().y - y0;
                self.offset = (o0 + dy / travel * self.max_offset()).clamp(0.0, self.max_offset());
            }
            let t = thumb(track, view.h, content_h, self.offset);
            let th = &ui.theme;
            let color = if resp.held || resp.hovered {
                th.text_dim
            } else {
                th.line
            };
            let surface = th.surface;
            ui.dl.fill_rect(track, surface);
            ui.dl.fill_rect(t.inset_xy(2.0, 0.0), color);
        }
        ui.dl.push_clip(view);
        view
    }

    pub fn end(&mut self, ui: &mut Ui) {
        ui.dl.pop_clip();
    }
}
