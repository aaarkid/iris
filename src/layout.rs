use crate::draw::DrawList;
use crate::geom::Rect;
use crate::text::{self, Align, TextMeasure};
use crate::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    Px(f32),
    Frac(f32),
    Fill(f32),
}

// Round edges from the running float offset so cells tile without gaps.
fn spans(total: f32, sizes: &[Size], gap: f32) -> Vec<(f32, f32)> {
    let gaps = gap * sizes.len().saturating_sub(1) as f32;
    let avail = (total - gaps).max(0.0);
    let fixed = |s: &Size| match *s {
        Size::Px(p) => p,
        Size::Frac(f) => avail * f,
        Size::Fill(_) => 0.0,
    };
    let used: f32 = sizes.iter().map(fixed).sum();
    let weights: f32 = sizes
        .iter()
        .map(|s| if let Size::Fill(w) = *s { w } else { 0.0 })
        .sum();
    let rest = (avail - used).max(0.0);
    let mut at = 0.0f32;
    sizes
        .iter()
        .map(|s| {
            let len = match *s {
                Size::Fill(w) if weights > 0.0 => rest * w / weights,
                _ => fixed(s),
            };
            let start = at.round().min(total);
            let end = (at + len).round().min(total);
            at += len + gap;
            (start, (end - start).max(0.0))
        })
        .collect()
}

pub fn row(r: Rect, sizes: &[Size], gap: f32) -> Vec<Rect> {
    let r = r.snapped();
    spans(r.w, sizes, gap)
        .into_iter()
        .map(|(o, l)| Rect::new(r.x + o, r.y, l, r.h))
        .collect()
}

pub fn col(r: Rect, sizes: &[Size], gap: f32) -> Vec<Rect> {
    let r = r.snapped();
    spans(r.h, sizes, gap)
        .into_iter()
        .map(|(o, l)| Rect::new(r.x, r.y + o, r.w, l))
        .collect()
}

pub fn grid(r: Rect, cols: usize, rows: usize, gap: f32) -> Vec<Rect> {
    let rows = col(r, &vec![Size::Fill(1.0); rows], gap);
    rows.iter()
        .flat_map(|rr| row(*rr, &vec![Size::Fill(1.0); cols], gap))
        .collect()
}

pub fn row_from_right(r: Rect, widths: &[f32], gap: f32) -> Vec<Rect> {
    let mut x = r.right().round();
    widths
        .iter()
        .map(|w| {
            x -= w.round();
            let cell = Rect::new(x, r.y.round(), w.round(), r.h.round());
            x -= gap;
            cell
        })
        .collect()
}

pub fn button_width(m: &dyn TextMeasure, theme: &Theme, label: &str) -> f32 {
    (m.width(label, theme.font_small) + 2.0 * theme.button_pad_x)
        .max(theme.button_h)
        .ceil()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelFrame {
    pub rect: Rect,
    pub header: Rect,
    pub close: Option<Rect>,
    pub body: Rect,
}

impl PanelFrame {
    pub fn new(rect: Rect, theme: &Theme, closable: bool) -> Self {
        let rect = rect.snapped();
        let (header, rest) = rect.split_top(theme.header_h);
        let side = theme.button_h;
        let close = closable.then(|| {
            let y = header.y + ((header.h - side) * 0.5).floor();
            Rect::new(header.right() - theme.pad - side, y, side, side)
        });
        let body = rest.inset(theme.pad).snapped();
        Self {
            rect,
            header,
            close,
            body,
        }
    }

    pub fn title_rect(&self, theme: &Theme) -> Rect {
        let right = self
            .close
            .map_or(self.header.right() - theme.pad, |c| c.x - theme.gap);
        let x = self.header.x + theme.pad;
        Rect::new(x, self.header.y, (right - x).max(0.0), self.header.h)
    }

    pub fn draw(&self, dl: &mut DrawList, theme: &Theme, m: &dyn TextMeasure, title: &str) {
        dl.fill_rect(self.rect, theme.panel);
        let tr = self.title_rect(theme);
        let t = text::fit_text(m, title, theme.font_title, tr.w);
        let at = text::place(m, &t, theme.font_title, tr, Align::Start);
        dl.text(at, &t, theme.font_title, theme.text);
        let h = self.header;
        dl.hline(h.x, h.right(), h.bottom() - 1.0, theme.hairline, theme.line);
        dl.stroke_rect(self.rect, theme.hairline, theme.line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::MonoMeasure;

    #[test]
    fn rows_tile_without_gaps_and_text_fits_with_ellipsis() {
        let cells = row(
            Rect::new(0.0, 0.0, 301.0, 20.0),
            &[Size::Px(50.0), Size::Fill(1.0), Size::Fill(2.0)],
            8.0,
        );
        assert_eq!(cells[0].right() + 8.0, cells[1].x);
        assert_eq!(cells[1].right() + 8.0, cells[2].x);
        assert_eq!(cells[2].right(), 301.0);
        let m = MonoMeasure::default();
        assert_eq!(text::fit_text(&m, "Lorem ipsum", 28.0, 100.0), "Lore..");
        assert_eq!(text::fit_text(&m, "ok", 28.0, 100.0), "ok");
    }
}
