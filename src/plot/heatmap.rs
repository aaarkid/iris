use crate::color::Color;
use crate::draw::DrawList;
use crate::geom::Rect;

const STOPS: [(f32, Color); 4] = [
    (0.0, Color::rgb(22, 18, 58)),
    (0.4, Color::rgb(24, 138, 148)),
    (0.75, Color::rgb(240, 168, 60)),
    (1.0, Color::rgb(250, 248, 240)),
];

// Piecewise linear over the stops; t is clamped to 0..1, NaN maps to the first stop.
pub fn lut(t: f32) -> Color {
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    let i = STOPS
        .iter()
        .rposition(|s| s.0 <= t)
        .unwrap_or(0)
        .min(STOPS.len() - 2);
    let (a, b) = (STOPS[i], STOPS[i + 1]);
    let k = (t - a.0) / (b.0 - a.0);
    let mix = |x: f32, y: f32| x + (y - x) * k;
    Color {
        r: mix(a.1.r, b.1.r),
        g: mix(a.1.g, b.1.g),
        b: mix(a.1.b, b.1.b),
        a: 1.0,
    }
}

// Column-major cells; column `head` is the oldest, so pushing a column overwrites it in place.
#[derive(Clone, Debug)]
pub struct Heatmap {
    cols: usize,
    rows: usize,
    data: Vec<f32>,
    head: usize,
    pub range: Option<(f32, f32)>,
}

impl Heatmap {
    pub fn new(cols: usize, rows: usize) -> Self {
        let (cols, rows) = (cols.max(1), rows.max(1));
        Self {
            cols,
            rows,
            data: vec![f32::NAN; cols * rows],
            head: 0,
            range: None,
        }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.cols, self.rows)
    }

    fn at(&self, col: usize, row: usize) -> usize {
        ((self.head + col) % self.cols) * self.rows + row
    }

    pub fn get(&self, col: usize, row: usize) -> f32 {
        self.data[self.at(col, row)]
    }

    pub fn set(&mut self, col: usize, row: usize, v: f32) {
        if col < self.cols && row < self.rows {
            let i = self.at(col, row);
            self.data[i] = v;
        }
    }

    pub fn push_column(&mut self, values: &[f32]) {
        let start = self.head * self.rows;
        for (r, cell) in self.data[start..start + self.rows].iter_mut().enumerate() {
            *cell = values.get(r).copied().unwrap_or(f32::NAN);
        }
        self.head = (self.head + 1) % self.cols;
    }

    fn bounds(&self) -> (f32, f32) {
        self.range.unwrap_or_else(|| {
            let finite = self.data.iter().copied().filter(|v| v.is_finite());
            finite.fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
                (lo.min(v), hi.max(v))
            })
        })
    }

    // Row 0 at the bottom; cell edges round from float positions so the quads tile without seams.
    pub fn draw(&self, dl: &mut DrawList, r: Rect) {
        let (lo, hi) = self.bounds();
        let span = if hi > lo { hi - lo } else { 1.0 };
        let xs: Vec<f32> = (0..=self.cols)
            .map(|c| (r.x + r.w * c as f32 / self.cols as f32).round())
            .collect();
        let ys: Vec<f32> = (0..=self.rows)
            .map(|k| (r.bottom() - r.h * k as f32 / self.rows as f32).round())
            .collect();
        for c in 0..self.cols {
            for k in 0..self.rows {
                let v = self.get(c, k);
                if v.is_finite() {
                    let cell = Rect::new(xs[c], ys[k + 1], xs[c + 1] - xs[c], ys[k] - ys[k + 1]);
                    dl.fill_rect(cell, lut((v - lo) / span));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heatmap_rolls_columns_and_lut_runs_dark_to_white() {
        let mut h = Heatmap::new(3, 2);
        for v in [1.0, 2.0, 3.0, 4.0] {
            h.push_column(&[v, v * 10.0]);
        }
        let row0: Vec<f32> = (0..3).map(|c| h.get(c, 0)).collect();
        assert_eq!((row0, h.get(2, 1)), (vec![2.0, 3.0, 4.0], 40.0));
        let luma = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
        let samples: Vec<f32> = (0..=10).map(|i| luma(lut(i as f32 / 10.0))).collect();
        assert!(samples.windows(2).all(|w| w[1] > w[0]));
        assert_eq!((lut(-1.0), lut(f32::NAN)), (lut(0.0), lut(0.0)));
        assert!(luma(lut(1.0)) > 0.95);
    }
}
