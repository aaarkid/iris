const EPS: f64 = 1e-9;
const SHRINK: f64 = 0.8;
const TIME_STEPS: [f64; 13] = [
    1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0,
];

// Smallest 1-2-5 x 10^k >= x.
pub fn nice_ceil(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut base = 10f64.powi(x.log10().floor() as i32);
    let mut m = x / base;
    // log10 can land one decade off right at powers of ten.
    if m >= 10.0 {
        m /= 10.0;
        base *= 10.0;
    }
    if m < 1.0 {
        m *= 10.0;
        base /= 10.0;
    }
    let step = [1.0, 2.0, 5.0]
        .into_iter()
        .find(|s| m <= s + EPS)
        .unwrap_or(10.0);
    step * base
}

pub fn tick_step(span: f64, max_ticks: usize) -> f64 {
    nice_ceil(span / max_ticks.max(1) as f64)
}

pub fn ticks(lo: f64, hi: f64, step: f64) -> impl Iterator<Item = f64> {
    let (first, last) = if step > 0.0 && lo.is_finite() && hi.is_finite() {
        (
            (lo / step - EPS).ceil() as i64,
            (hi / step + EPS).floor() as i64,
        )
    } else {
        (1, 0)
    };
    (first..=last).map(move |k| k as f64 * step)
}

pub fn decimals(step: f64) -> usize {
    if step >= 1.0 || step <= 0.0 {
        0
    } else {
        (-(step.log10() + EPS).floor()).clamp(0.0, 6.0) as usize
    }
}

pub fn fmt_tick(v: f64, step: f64) -> String {
    let v = if v.abs() < step * EPS { 0.0 } else { v };
    format!("{:.*}", decimals(step), v)
}

pub fn time_step(min_s: f64) -> f64 {
    TIME_STEPS
        .into_iter()
        .find(|s| s + EPS >= min_s)
        .unwrap_or_else(|| nice_ceil(min_s / 3600.0) * 3600.0)
}

pub fn fmt_age(age_s: f64, step: f64) -> String {
    if age_s < EPS {
        "0".to_owned()
    } else if step >= 60.0 {
        format!("-{}m", (age_s / 60.0).round())
    } else {
        format!("-{}s", age_s.round())
    }
}

// Grows at once; shrinks only when peak / 0.8 rounds to a smaller nice value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoScale {
    full: f64,
    floor: f64,
}

impl AutoScale {
    pub fn new(floor: f64) -> Self {
        let floor = if floor > 0.0 { nice_ceil(floor) } else { 1.0 };
        Self { full: floor, floor }
    }

    pub fn full(&self) -> f64 {
        self.full
    }

    pub fn update(&mut self, peak: f64) -> f64 {
        if !peak.is_finite() {
            return self.full;
        }
        let p = peak.abs();
        if p > self.full {
            self.full = nice_ceil(p);
        } else {
            let target = nice_ceil(p / SHRINK).max(self.floor);
            if target < self.full {
                self.full = target;
            }
        }
        self.full
    }
}
