use crate::color::Color;
use crate::geom::{Rect, Vec2};
use crate::text;
use crate::theme::Theme;
use crate::ui::Ui;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Normal,
    Dim,
    Ok,
    Warn,
    Alarm,
}

impl Tone {
    pub fn color(self, t: &Theme) -> Color {
        match self {
            Tone::Normal => t.text,
            Tone::Dim => t.text_dim,
            Tone::Ok => t.ok,
            Tone::Warn => t.warn,
            Tone::Alarm => t.alarm,
        }
    }
}

pub fn kv_rows(ui: &mut Ui, r: Rect, rows: &[(&str, &str, Tone)]) -> usize {
    let (size, row_h, gap) = (ui.theme.font_small, ui.theme.row_h, ui.theme.gap);
    let m = ui.measure();
    let widest = rows
        .iter()
        .map(|(k, _, _)| m.width(k, size))
        .fold(0.0f32, f32::max);
    let label_w = (widest + 2.0 * gap).min(r.w * 0.5).ceil();
    let mut drawn = 0;
    for (i, (k, v, tone)) in rows.iter().enumerate() {
        let y = r.y + i as f32 * row_h;
        if y + row_h > r.bottom() + 0.5 {
            break;
        }
        let row = Rect::new(r.x, y, r.w, row_h);
        let (key_cell, val_cell) = row.split_left(label_w);
        let m = ui.measure();
        let key = text::fit_text(m, k, size, key_cell.w - gap).into_owned();
        let val = text::fit_text(m, v, size, val_cell.w).into_owned();
        let at = text::place(m, &key, size, key_cell, text::Align::Start);
        let baseline = at.y;
        let (dim, fg) = (ui.theme.text_dim, tone.color(&ui.theme));
        ui.dl.text(at, &key, size, dim);
        ui.dl.text(Vec2::new(val_cell.x, baseline), &val, size, fg);
        drawn += 1;
    }
    drawn
}
