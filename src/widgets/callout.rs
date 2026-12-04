use super::kv::Tone;
use crate::geom::Rect;
use crate::text;
use crate::ui::Ui;

const STRIPE: f32 = 4.0;

pub fn callout_height(ui: &Ui, lines: usize) -> f32 {
    let th = &ui.theme;
    2.0 * th.gap + th.row_h * (lines as f32 + 1.0)
}

pub fn callout(ui: &mut Ui, r: Rect, tone: Tone, title: &str, lines: &[&str]) {
    let th = ui.theme.clone();
    let accent = match tone {
        Tone::Normal => th.accent,
        other => other.color(&th),
    };
    let r = r.snapped();
    let (dl, m) = ui.split();
    dl.fill_rect(r, th.surface);
    dl.stroke_rect(r, 1.0, th.line);
    dl.fill_rect(Rect::new(r.x, r.y, STRIPE, r.h), accent);
    let inner = Rect::new(
        r.x + STRIPE + th.pad,
        r.y + th.gap,
        r.w - STRIPE - 2.0 * th.pad,
        r.h - 2.0 * th.gap,
    );
    let rows = std::iter::once((title, th.text, th.font_small))
        .chain(lines.iter().map(|l| (*l, th.text_dim, th.font_small)));
    for (i, (s, color, size)) in rows.enumerate() {
        let row = Rect::new(inner.x, inner.y + i as f32 * th.row_h, inner.w, th.row_h);
        if row.bottom() > inner.bottom() + 0.5 {
            break;
        }
        let s = text::fit_text(m, s, size, row.w);
        let at = text::place(m, &s, size, row, text::Align::Start);
        dl.text(at, &s, size, color);
    }
}
