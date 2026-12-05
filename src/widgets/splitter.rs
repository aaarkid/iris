use crate::geom::{Rect, Vec2};
use crate::input::Key;
use crate::ui::{Id, Ui};

pub const HANDLE: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SplitAxis {
    // Panes side by side, divider vertical.
    #[default]
    Columns,
    Rows,
}

// Panes a and b around the handle; the first pane's share is clamped so both keep their minimum.
pub fn split(r: Rect, axis: SplitAxis, frac: f32, min_a: f32, min_b: f32) -> (Rect, Rect, Rect) {
    let len = match axis {
        SplitAxis::Columns => r.w,
        SplitAxis::Rows => r.h,
    };
    let avail = (len - HANDLE).max(0.0);
    let hi = (avail - min_b).max(0.0);
    let a = (avail * frac.clamp(0.0, 1.0))
        .round()
        .clamp(min_a.min(hi), hi);
    match axis {
        SplitAxis::Columns => {
            let (pa, rest) = r.split_left(a);
            let (h, pb) = rest.split_left(HANDLE);
            (pa, h, pb)
        }
        SplitAxis::Rows => {
            let (pa, rest) = r.split_top(a);
            let (h, pb) = rest.split_top(HANDLE);
            (pa, h, pb)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splitter {
    pub axis: SplitAxis,
    pub frac: f32,
    pub min: (f32, f32),
}

impl Splitter {
    pub fn new(axis: SplitAxis, frac: f32) -> Self {
        Self {
            axis,
            frac,
            min: (120.0, 120.0),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, id: impl Into<Id>, r: Rect) -> (Rect, Rect) {
        let r = r.snapped();
        let (_, h, _) = split(r, self.axis, self.frac, self.min.0, self.min.1);
        let grab = h.inset(-3.0);
        let resp = ui.interact(id, grab);
        let (len, pos) = match self.axis {
            SplitAxis::Columns => (r.w, ui.mouse().x - r.x),
            SplitAxis::Rows => (r.h, ui.mouse().y - r.y),
        };
        let avail = (len - HANDLE).max(1.0);
        if resp.held {
            self.frac = (pos - HANDLE * 0.5) / avail;
        }
        if resp.focused && (ui.input.key(Key::Left) || ui.input.key(Key::Up)) {
            self.frac -= 0.02;
        }
        if resp.focused && (ui.input.key(Key::Right) || ui.input.key(Key::Down)) {
            self.frac += 0.02;
        }
        let (a, h, b) = split(r, self.axis, self.frac, self.min.0, self.min.1);
        let along = match self.axis {
            SplitAxis::Columns => a.w,
            SplitAxis::Rows => a.h,
        };
        self.frac = along / avail;

        let th = &ui.theme;
        let bg = if resp.held || resp.hovered {
            th.hover
        } else {
            th.surface
        };
        let line = th.line;
        ui.dl.fill_rect(h, bg);
        let c = h.center();
        for k in [-6.0, 0.0, 6.0] {
            let p = match self.axis {
                SplitAxis::Columns => c + Vec2::new(0.0, k),
                SplitAxis::Rows => c + Vec2::new(k, 0.0),
            };
            ui.dl
                .fill_rect(Rect::new(p.x - 1.0, p.y - 1.0, 2.0, 2.0), line);
        }
        ui.focus_ring(&resp, h);
        (a, b)
    }
}
