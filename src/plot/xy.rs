use super::scale::{fmt_tick, tick_step, ticks};
use crate::color::Color;
use crate::geom::{Rect, Vec2};
use crate::text::{self, Align};
use crate::ui::Ui;

const PICK_PX: f32 = 24.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Line,
    Scatter,
}

#[derive(Clone, Copy, Debug)]
pub struct Series<'a> {
    pub name: &'a str,
    pub points: &'a [[f64; 2]],
    pub color: Color,
    pub style: Style,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    pub lo: f64,
    pub hi: f64,
    pub step: f64,
}

// Data range widened out to whole 1-2-5 ticks; a flat range is padded so it never collapses.
pub fn nice_axis(lo: f64, hi: f64, max_ticks: usize) -> Axis {
    let (lo, hi) = if hi > lo {
        (lo, hi)
    } else {
        (lo - 0.5 * lo.abs().max(1.0), hi + 0.5 * hi.abs().max(1.0))
    };
    let step = tick_step(hi - lo, max_ticks.max(2));
    Axis {
        lo: (lo / step).floor() * step,
        hi: (hi / step).ceil() * step,
        step,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mapping {
    pub plot: Rect,
    pub x: Axis,
    pub y: Axis,
}

impl Mapping {
    pub fn to_screen(&self, p: [f64; 2]) -> Vec2 {
        let kx = (p[0] - self.x.lo) / (self.x.hi - self.x.lo);
        let ky = (p[1] - self.y.lo) / (self.y.hi - self.y.lo);
        Vec2::new(
            self.plot.x + kx as f32 * self.plot.w,
            self.plot.bottom() - ky as f32 * self.plot.h,
        )
    }

    pub fn to_data(&self, s: Vec2) -> [f64; 2] {
        let kx = f64::from((s.x - self.plot.x) / self.plot.w);
        let ky = f64::from((self.plot.bottom() - s.y) / self.plot.h);
        [
            self.x.lo + kx * (self.x.hi - self.x.lo),
            self.y.lo + ky * (self.y.hi - self.y.lo),
        ]
    }
}

// (series, point) nearest to `at` in screen pixels, within `radius`.
pub fn nearest(series: &[Series], map: &Mapping, at: Vec2, radius: f32) -> Option<(usize, usize)> {
    let mut best: Option<((usize, usize), f32)> = None;
    for (si, s) in series.iter().enumerate() {
        for (pi, p) in s.points.iter().enumerate() {
            let d = (map.to_screen(*p) - at).length();
            if d <= radius && best.is_none_or(|b| d < b.1) {
                best = Some(((si, pi), d));
            }
        }
    }
    best.map(|b| b.0)
}

fn data_range(series: &[Series], k: usize) -> Option<(f64, f64)> {
    let vals = series
        .iter()
        .flat_map(|s| s.points.iter().map(move |p| p[k]))
        .filter(|v| v.is_finite());
    vals.fold(None, |acc, v| {
        Some(acc.map_or((v, v), |(lo, hi): (f64, f64)| (lo.min(v), hi.max(v))))
    })
}

#[derive(Clone, Debug, Default)]
pub struct XyPlot {
    pub hover: Option<(usize, usize)>,
    pub cursor: Option<[f64; 2]>,
}

impl XyPlot {
    pub fn show(&mut self, ui: &mut Ui, r: Rect, series: &[Series]) {
        let th = ui.theme.clone();
        let r = r.snapped();
        let size = th.font_small;
        let (xr, yr) = match (data_range(series, 0), data_range(series, 1)) {
            (Some(x), Some(y)) => (x, y),
            _ => ((0.0, 1.0), (0.0, 1.0)),
        };
        let probe = Rect::new(r.x, r.y, r.w, r.h - size - th.gap);
        let y = nice_axis(yr.0, yr.1, (probe.h / 60.0) as usize);
        let label_w = ticks(y.lo, y.hi, y.step)
            .map(|v| ui.measure().width(&fmt_tick(v, y.step), size))
            .fold(0.0f32, f32::max);
        let (axis_x, rest) = r.split_bottom(size + 2.0 * th.gap);
        let (axis_y, plot) = rest.split_left((label_w + 2.0 * th.gap).ceil());
        let x = nice_axis(xr.0, xr.1, (plot.w / 120.0) as usize);
        let map = Mapping { plot, x, y };

        let (dl, m) = ui.split();
        dl.fill_rect(plot, th.surface);
        for v in ticks(x.lo, x.hi, x.step) {
            let sx = map.to_screen([v, y.lo]).x;
            dl.vline(
                sx,
                plot.y,
                plot.bottom(),
                1.0,
                if v == 0.0 { th.line } else { th.grid },
            );
            let s = fmt_tick(v, x.step);
            let w = m.width(&s, size);
            let lx = (sx - w * 0.5).clamp(axis_x.x, axis_x.right() - w);
            dl.text(
                Vec2::new(lx, axis_x.bottom() - th.gap - size * 0.25),
                &s,
                size,
                th.text_dim,
            );
        }
        for v in ticks(y.lo, y.hi, y.step) {
            let sy = map.to_screen([x.lo, v]).y;
            dl.hline(
                plot.x,
                plot.right(),
                sy,
                1.0,
                if v == 0.0 { th.line } else { th.grid },
            );
            let s = fmt_tick(v, y.step);
            let cell = Rect::new(axis_y.x, sy - size, axis_y.w - th.gap, 2.0 * size);
            let at = text::place(m, &s, size, cell, Align::End);
            dl.text(at, &s, size, th.text_dim);
        }

        dl.push_clip(plot);
        for s in series {
            let pts: Vec<Vec2> = s.points.iter().map(|p| map.to_screen(*p)).collect();
            match s.style {
                Style::Line => dl.polyline(&pts, 2.0, s.color),
                Style::Scatter => {
                    for p in &pts {
                        dl.fill_rect(Rect::new(p.x - 3.0, p.y - 3.0, 6.0, 6.0), s.color);
                    }
                }
            }
        }
        dl.pop_clip();
        dl.stroke_rect(plot, 1.0, th.line);

        let names: f32 = series.iter().map(|s| m.width(s.name, size)).sum();
        let legend_w = names + 3.0 * th.gap * series.len() as f32 + th.gap;
        if !series.is_empty() {
            let legend = Rect::new(
                plot.right() - legend_w - th.gap,
                plot.y + th.gap,
                legend_w,
                size + th.gap,
            );
            dl.fill_rect(legend, th.scrim);
            let mut lx = legend.x + 2.0 * th.gap;
            for s in series {
                dl.text(
                    Vec2::new(lx, legend.y + th.gap * 0.5 + size * 0.75),
                    s.name,
                    size,
                    s.color,
                );
                lx += m.width(s.name, size) + 3.0 * th.gap;
            }
        }

        let mouse = ui.mouse();
        let over = ui.hovered(plot);
        self.hover = over
            .then(|| nearest(series, &map, mouse, PICK_PX))
            .flatten();
        self.cursor = over.then(|| map.to_data(mouse));
        let Some(cursor) = self.cursor else {
            return;
        };
        let (dl, m) = ui.split();
        let hair = th.text_dim.with_alpha(0.5);
        dl.vline(mouse.x, plot.y, plot.bottom(), 1.0, hair);
        dl.hline(plot.x, plot.right(), mouse.y, 1.0, hair);
        let (p, color) = match self.hover {
            Some((si, pi)) => {
                let p = series[si].points[pi];
                let sp = map.to_screen(p);
                dl.stroke_rect(Rect::new(sp.x - 6.0, sp.y - 6.0, 12.0, 12.0), 2.0, th.text);
                (p, series[si].color)
            }
            None => (cursor, th.text_dim),
        };
        let fine = |step: f64| step / 10.0;
        let label = format!(
            "({}, {})",
            fmt_tick(p[0], fine(x.step)),
            fmt_tick(p[1], fine(y.step))
        );
        let w = m.width(&label, size) + 2.0 * th.gap;
        let tag = Rect::new(plot.x + th.gap, plot.y + th.gap, w, size + th.gap);
        dl.fill_rect(tag, th.scrim);
        dl.text(
            Vec2::new(tag.x + th.gap, tag.y + th.gap * 0.5 + size * 0.75),
            &label,
            size,
            color,
        );
    }
}

pub fn sparkline(dl: &mut crate::draw::DrawList, r: Rect, values: &[f32], color: Color) {
    let finite = values.iter().copied().filter(|v| v.is_finite());
    let Some((lo, hi)) = finite.fold(None, |acc: Option<(f32, f32)>, v| {
        Some(acc.map_or((v, v), |(a, b)| (a.min(v), b.max(v))))
    }) else {
        return;
    };
    let (lo, hi) = if hi > lo {
        (lo, hi)
    } else {
        (lo - 1.0, hi + 1.0)
    };
    let inner = r.inset(2.0);
    let n = values.len().max(2) - 1;
    let pt = |i: usize, v: f32| {
        Vec2::new(
            inner.x + inner.w * i as f32 / n as f32,
            inner.bottom() - (v - lo) / (hi - lo) * inner.h,
        )
    };
    let pts: Vec<Vec2> = values
        .iter()
        .enumerate()
        .filter(|(_, v)| v.is_finite())
        .map(|(i, v)| pt(i, *v))
        .collect();
    dl.polyline(&pts, 1.5, color);
    if let Some(last) = pts.last() {
        dl.fill_rect(Rect::new(last.x - 2.0, last.y - 2.0, 4.0, 4.0), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xy_axes_snap_to_ticks_and_nearest_picks_closest() {
        let x = nice_axis(0.3, 9.2, 5);
        assert_eq!((x.lo, x.hi, x.step), (0.0, 10.0, 2.0));
        let flat = nice_axis(3.0, 3.0, 4);
        assert!(flat.lo < 3.0 && flat.hi > 3.0);
        let pts = [[0.0, 0.0], [5.0, 5.0], [10.0, 10.0]];
        let s = [Series {
            name: "a",
            points: &pts,
            color: Color::WHITE,
            style: Style::Line,
        }];
        let axis = Axis {
            lo: 0.0,
            hi: 10.0,
            step: 2.0,
        };
        let map = Mapping {
            plot: Rect::new(0.0, 0.0, 100.0, 100.0),
            x: axis,
            y: axis,
        };
        assert_eq!(map.to_screen([5.0, 5.0]), Vec2::new(50.0, 50.0));
        assert_eq!(nearest(&s, &map, Vec2::new(55.0, 45.0), 24.0), Some((0, 1)));
        assert_eq!(nearest(&s, &map, Vec2::new(30.0, 70.0), 10.0), None);
    }
}
