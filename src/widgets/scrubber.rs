use super::button::button;
use crate::color::Color;
use crate::geom::Rect;
use crate::input::Key;
use crate::layout;
use crate::text::{self, Align};
use crate::ui::{Id, Ui};

const PIP: f32 = 11.0;
const HEAD: f32 = 17.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Span {
    Above,
    Below,
    #[default]
    Across,
    Tall,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub t: f64,
    pub color: Color,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrubResponse {
    pub toggled: bool,
    pub seek: Option<f64>,
}

pub fn mmss(t_s: f64) -> String {
    let s = t_s.max(0.0).floor() as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

pub fn x_of(track: Rect, t: f64, range: (f64, f64)) -> f32 {
    let span = (range.1 - range.0).max(1e-9);
    track.x + ((t - range.0) / span).clamp(0.0, 1.0) as f32 * track.w
}

pub fn time_at(track: Rect, x: f32, range: (f64, f64)) -> f64 {
    let k = if track.w > 0.0 {
        ((x - track.x) / track.w).clamp(0.0, 1.0)
    } else {
        0.0
    };
    range.0 + f64::from(k) * (range.1 - range.0)
}

pub fn scrubber(
    ui: &mut Ui,
    id: impl Into<Id>,
    r: Rect,
    playing: bool,
    t: f64,
    range: (f64, f64),
    marks: &[Mark],
) -> ScrubResponse {
    let th = ui.theme.clone();
    let base = id.into().0;
    let r = r.snapped();
    ui.dl.fill_rect(r, th.surface);
    ui.dl.stroke_rect(r, 1.0, th.line);
    let inner = r.inset_xy(th.gap * 2.0, ((r.h - th.button_h) * 0.5).floor());
    let m = ui.measure();
    let play_w = layout::button_width(m, &th, "Pause");
    let time_w = (m.width("00:00", th.font_small) + 2.0 * th.gap).ceil();
    let (play, rest) = inner.split_left(play_w);
    let (time, mid) = rest.split_right(time_w);
    let track = mid.inset_xy(th.gap * 3.0, 0.0);

    let label = if playing { "Pause" } else { "Play" };
    let mut out = ScrubResponse {
        toggled: button(ui, base ^ 1, play, label).clicked,
        seek: None,
    };
    let resp = ui.interact(base ^ 2, track);
    if resp.held {
        out.seek = Some(time_at(track, ui.mouse().x, range));
    }
    let step = (range.1 - range.0) * 0.05;
    if resp.focused && ui.input.key(Key::Left) {
        out.seek = Some((t - step).max(range.0));
    }
    if resp.focused && ui.input.key(Key::Right) {
        out.seek = Some((t + step).min(range.1));
    }

    let (dl, m) = ui.split();
    let cy = track.center().y.floor();
    let head = x_of(track, out.seek.unwrap_or(t), range);
    dl.hline(track.x, track.right(), cy, 1.0, th.line);
    dl.hline(track.x, head, cy, 1.0, th.accent);
    for mk in marks.iter().filter(|mk| mk.t >= range.0 && mk.t <= range.1) {
        let (top, bottom) = match mk.span {
            Span::Above => (-PIP, 0.0),
            Span::Below => (0.0, PIP),
            Span::Across => (-PIP, PIP),
            Span::Tall => (-HEAD, HEAD),
        };
        let x = x_of(track, mk.t, range);
        dl.vline(x, cy + top, cy + bottom + 1.0, 1.0, mk.color);
    }
    dl.vline(head, cy - HEAD, cy + HEAD + 1.0, 2.0, th.text);
    let readout = mmss(out.seek.unwrap_or(t));
    let at = text::place(m, &readout, th.font_small, time, Align::End);
    dl.text(at, &readout, th.font_small, th.text);
    ui.focus_ring(&resp, track);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_maps_time_both_ways_and_clock_reads_mm_ss() {
        let track = Rect::new(100.0, 0.0, 400.0, 20.0);
        let range = (30.0, 90.0);
        assert_eq!(x_of(track, 45.0, range), 200.0);
        assert_eq!(time_at(track, 200.0, range), 45.0);
        assert_eq!(
            (x_of(track, -5.0, range), time_at(track, 900.0, range)),
            (100.0, 90.0)
        );
        assert_eq!(
            (mmss(75.9), mmss(3605.0), mmss(-2.0)),
            ("01:15".to_owned(), "60:05".to_owned(), "00:00".to_owned())
        );
    }
}
