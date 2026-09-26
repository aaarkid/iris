use super::ring::{right_edge, Bucket, BucketStore};
use super::scale::{self, AutoScale};
use crate::color::Color;
use crate::draw::DrawList;
use crate::geom::{Rect, Vec2};
use crate::text::TextMeasure;
use crate::theme::Theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RangeMode {
    #[default]
    Symmetric,
    ZeroBased,
}

// 1 px clear of the frame at the top, 2 px at the bottom.
pub fn value_y(plot: Rect, mode: RangeMode, full: f64, v: f32) -> f32 {
    let (top, bottom) = (plot.y + 1.0, plot.bottom() - 2.0);
    if full.is_nan() || full <= 0.0 || !v.is_finite() {
        return bottom;
    }
    let k = (v as f64 / full) as f32;
    let y = match mode {
        RangeMode::Symmetric => (top + bottom) * 0.5 - k * (bottom - top) * 0.5,
        RangeMode::ZeroBased => bottom - k * (bottom - top),
    };
    y.clamp(top, bottom)
}

// Stretch each run to touch the previous one so steep edges stay connected.
pub fn column_runs(
    cols: &[Bucket],
    plot: Rect,
    mode: RangeMode,
    full: f64,
) -> Vec<(usize, f32, f32)> {
    let mut out = Vec::with_capacity(cols.len());
    let mut prev: Option<(f32, f32)> = None;
    for (c, b) in cols.iter().enumerate() {
        if b.is_empty() {
            prev = None;
            continue;
        }
        let top = value_y(plot, mode, full, b.max).floor();
        let bottom = value_y(plot, mode, full, b.min).floor();
        let (mut t, mut m) = (top, bottom);
        if let Some((pt, pb)) = prev {
            m = m.max(pt);
            t = t.min(pb);
        }
        out.push((c, t, m));
        prev = Some((top, bottom));
    }
    out
}

#[derive(Clone, Debug)]
pub struct StripChart {
    pub window: f64,
    pub mode: RangeMode,
    pub scale: AutoScale,
}

impl StripChart {
    pub fn new(window_s: f64, mode: RangeMode, floor: f64) -> Self {
        Self {
            window: window_s,
            mode,
            scale: AutoScale::new(floor),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        dl: &mut DrawList,
        theme: &Theme,
        m: &dyn TextMeasure,
        r: Rect,
        store: &BucketStore,
        series: &[(usize, Color)],
        t_now: f64,
    ) {
        let size = theme.font_small;
        let (axis, plot) = r.snapped().split_bottom(size + theme.gap);
        if plot.w < 4.0 || plot.h < 4.0 || self.window <= 0.0 {
            return;
        }
        let peak = series
            .iter()
            .map(|(s, _)| store.peak_abs(*s))
            .fold(0.0f32, f32::max);
        let full = self.scale.update(peak as f64);
        dl.fill_rect(plot, theme.surface);

        let n_cols = (plot.w - 2.0) as usize;
        let inner = n_cols as f32;
        let label_min = m.width("-00s", size) + 2.0 * theme.gap;
        let step = scale::time_step(self.window * (label_min / plot.w) as f64);
        let baseline = axis.bottom() - (axis.h - size * 0.62) * 0.5;
        for age in scale::ticks(0.0, self.window, step) {
            let x = plot.right() - 1.0 - (age / self.window) as f32 * inner;
            if x > plot.x + 1.0 && x < plot.right() - 1.0 {
                dl.vline(x, plot.y + 1.0, plot.bottom() - 1.0, 1.0, theme.grid);
            }
            let label = scale::fmt_age(age, step);
            let w = m.width(&label, size);
            let lx = (x - w * 0.5).clamp(plot.x, plot.right() - w);
            dl.text(Vec2::new(lx, baseline), &label, size, theme.text_dim);
        }
        if self.mode == RangeMode::Symmetric {
            let y = value_y(plot, self.mode, full, 0.0);
            dl.hline(plot.x + 1.0, plot.right() - 1.0, y, 1.0, theme.line);
        }

        let col_s = self.window / n_cols.max(1) as f64;
        let t_right = right_edge(t_now, col_s);
        for &(s, color) in series {
            let cols = store.columns(s, t_right, self.window, n_cols);
            for (c, top, bottom) in column_runs(&cols, plot, self.mode, full) {
                dl.vline(plot.x + 1.0 + c as f32, top, bottom + 1.0, 1.0, color);
            }
        }
        dl.stroke_rect(plot, 1.0, theme.line);

        let f = scale::fmt_tick(full, full);
        let (hi, lo) = match self.mode {
            RangeMode::Symmetric => (format!("+{f}"), format!("-{f}")),
            RangeMode::ZeroBased => (f, "0".to_owned()),
        };
        let x = plot.x + 6.0;
        dl.text(
            Vec2::new(x, plot.y + 4.0 + size * 0.75),
            &hi,
            size,
            theme.text_dim,
        );
        dl.text(
            Vec2::new(x, plot.bottom() - 4.0 - size * 0.25),
            &lo,
            size,
            theme.text_dim,
        );
    }
}
