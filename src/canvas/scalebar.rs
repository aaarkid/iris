use crate::draw::DrawList;
use crate::geom::{Rect, Vec2};
use crate::text::TextMeasure;
use crate::theme::Theme;

const STEPS: [f64; 9] = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0];

// `size` is world units per one of this unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unit {
    pub name: &'static str,
    pub size: f64,
    pub steps: &'static [f64],
}

pub const METRES: Unit = Unit {
    name: "m",
    size: 1.0,
    steps: &STEPS,
};

pub const KILOMETRES: Unit = Unit {
    name: "km",
    size: 1000.0,
    steps: &STEPS,
};

pub const METRIC: [Unit; 2] = [METRES, KILOMETRES];

#[derive(Clone, Copy, Debug)]
pub struct ScaleBar<'a> {
    pub units: &'a [Unit],
    pub max_px: f32,
    pub inset: f32,
}

impl Default for ScaleBar<'_> {
    fn default() -> Self {
        Self {
            units: &METRIC,
            max_px: 160.0,
            inset: 20.0,
        }
    }
}

impl ScaleBar<'_> {
    // Longest step that fits in `max_px`; the shortest when nothing fits.
    pub fn pick(&self, scale: f64) -> Option<(f32, String)> {
        let all = || {
            self.units
                .iter()
                .flat_map(|u| u.steps.iter().map(move |&s| (s * u.size, s, u.name)))
        };
        let fits = |len: f64| len * scale <= f64::from(self.max_px) + 1e-6;
        let best = all()
            .filter(|c| fits(c.0))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .or_else(|| all().min_by(|a, b| a.0.total_cmp(&b.0)))?;
        let (len, step, name) = best;
        let label = if step.fract() == 0.0 {
            format!("{step:.0} {name}")
        } else {
            format!("{step} {name}")
        };
        Some(((len * scale) as f32, label))
    }

    pub fn draw(
        &self,
        dl: &mut DrawList,
        theme: &Theme,
        m: &dyn TextMeasure,
        view: Rect,
        scale: f64,
    ) {
        let Some((len, label)) = self.pick(scale) else {
            return;
        };
        let (size, pad) = (theme.font, 12.0);
        let w = len.max(m.width(&label, size)) + 2.0 * pad;
        let h = size + 34.0;
        let r = Rect::new(view.x + self.inset, view.bottom() - self.inset - h, w, h);
        dl.fill_rect(r, theme.scrim);
        let (bx, by) = (r.x + pad, r.bottom() - 14.0);
        dl.fill_rect(Rect::new(bx, by - 3.0, len, 3.0), theme.text);
        dl.fill_rect(Rect::new(bx, by - 10.0, 2.0, 10.0), theme.text);
        dl.fill_rect(Rect::new(bx + len - 2.0, by - 10.0, 2.0, 10.0), theme.text);
        dl.text(Vec2::new(bx, r.y + size), &label, size, theme.text);
    }
}
