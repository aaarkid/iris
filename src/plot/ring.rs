const EPS: f64 = 1e-6;
const MAX_BUCKETS: usize = 1 << 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bucket {
    pub min: f32,
    pub max: f32,
}

impl Bucket {
    // Inverted bounds make merging into an empty bucket a plain min/max.
    pub const EMPTY: Bucket = Bucket {
        min: f32::INFINITY,
        max: f32::NEG_INFINITY,
    };

    pub fn new(min: f32, max: f32) -> Self {
        Self { min, max }
    }

    pub fn is_empty(&self) -> bool {
        self.min > self.max
    }

    pub fn add(&mut self, v: f32) {
        self.min = self.min.min(v);
        self.max = self.max.max(v);
    }

    pub fn merge(&mut self, o: Bucket) {
        self.min = self.min.min(o.min);
        self.max = self.max.max(o.max);
    }
}

#[derive(Clone, Debug)]
struct Ring {
    data: Vec<Bucket>,
    head: usize,
    len: usize,
}

impl Ring {
    fn new(cap: usize) -> Self {
        Self {
            data: vec![Bucket::EMPTY; cap],
            head: 0,
            len: 0,
        }
    }

    fn push(&mut self, b: Bucket) {
        let cap = self.data.len();
        if self.len < cap {
            self.data[(self.head + self.len) % cap] = b;
            self.len += 1;
        } else {
            self.data[self.head] = b;
            self.head = (self.head + 1) % cap;
        }
    }

    fn get(&self, i: usize) -> Bucket {
        if i < self.len {
            self.data[(self.head + i) % self.data.len()]
        } else {
            Bucket::EMPTY
        }
    }

    fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }
}

// Bucket k covers [k * period, (k + 1) * period).
#[derive(Clone, Debug)]
pub struct BucketStore {
    period: f64,
    rings: Vec<Ring>,
    open: Vec<Bucket>,
    open_k: i64,
    started: bool,
}

impl BucketStore {
    pub fn new(series: usize, window_s: f64, period_s: f64) -> Self {
        let period = if period_s.is_finite() && period_s > 0.0 {
            period_s
        } else {
            1.0
        };
        let cap = ((window_s / period).ceil().max(1.0) as usize + 1).min(MAX_BUCKETS);
        Self {
            period,
            rings: (0..series).map(|_| Ring::new(cap)).collect(),
            open: vec![Bucket::EMPTY; series],
            open_k: 0,
            started: false,
        }
    }

    pub fn period(&self) -> f64 {
        self.period
    }

    pub fn series(&self) -> usize {
        self.rings.len()
    }

    pub fn clear(&mut self) {
        self.rings.iter_mut().for_each(Ring::clear);
        self.open.fill(Bucket::EMPTY);
        self.started = false;
    }

    pub fn push(&mut self, t_s: f64, values: &[f32]) {
        let k = (t_s / self.period + EPS).floor() as i64;
        if self.started && k < self.open_k {
            self.clear();
        }
        if !self.started {
            self.open_k = k;
            self.started = true;
        }
        if k > self.open_k {
            let cap = self.rings.first().map_or(0, |r| r.data.len()) as i64;
            let skipped = (k - self.open_k - 1).min(cap);
            for (ring, open) in self.rings.iter_mut().zip(&mut self.open) {
                ring.push(*open);
                for _ in 0..skipped {
                    ring.push(Bucket::EMPTY);
                }
                *open = Bucket::EMPTY;
            }
            self.open_k = k;
        }
        for (open, v) in self.open.iter_mut().zip(values) {
            if v.is_finite() {
                open.add(*v);
            }
        }
    }

    pub fn bucket(&self, s: usize, k: i64) -> Bucket {
        if !self.started || s >= self.rings.len() {
            return Bucket::EMPTY;
        }
        if k == self.open_k {
            return self.open[s];
        }
        let ring = &self.rings[s];
        let first = self.open_k - ring.len as i64;
        if k < first || k > self.open_k {
            return Bucket::EMPTY;
        }
        ring.get((k - first) as usize)
    }

    // Merge every bucket overlapping the column so spikes survive decimation.
    pub fn columns(&self, s: usize, t_right: f64, window: f64, n_cols: usize) -> Vec<Bucket> {
        let mut out = vec![Bucket::EMPTY; n_cols];
        if n_cols == 0 || !self.started || s >= self.rings.len() {
            return out;
        }
        let col_s = window / n_cols as f64;
        let first = self.open_k - self.rings[s].len as i64;
        for (c, col) in out.iter_mut().enumerate() {
            let t0 = t_right - window + c as f64 * col_s;
            let k0 = (t0 / self.period + EPS).floor() as i64;
            let k1 = (((t0 + col_s) / self.period - EPS).ceil() as i64 - 1).max(k0);
            for k in k0.max(first)..=k1.min(self.open_k) {
                col.merge(self.bucket(s, k));
            }
        }
        out
    }

    pub fn peak_abs(&self, s: usize) -> f32 {
        let mut all = self.open.get(s).copied().unwrap_or(Bucket::EMPTY);
        if let Some(r) = self.rings.get(s) {
            (0..r.len).for_each(|i| all.merge(r.get(i)));
        }
        if all.is_empty() {
            0.0
        } else {
            all.min.abs().max(all.max.abs())
        }
    }
}

// Snap to a column boundary from t = 0 so buckets keep their column while scrolling.
pub fn right_edge(t_now: f64, col_s: f64) -> f64 {
    ((t_now / col_s + EPS).floor() + 1.0) * col_s
}
