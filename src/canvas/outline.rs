fn dist_seg(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

// Iterative Douglas-Peucker between a and b; b may run past the end and wraps.
fn mark(pts: &[[f64; 2]], a: usize, b: usize, tol: f64, keep: &mut [bool]) {
    let n = pts.len();
    let mut stack = vec![(a, b)];
    while let Some((a, b)) = stack.pop() {
        let (pa, pb) = (pts[a % n], pts[b % n]);
        let far = (a + 1..b)
            .map(|i| (i, dist_seg(pts[i % n], pa, pb)))
            .max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((i, _)) = far.filter(|f| f.1 > tol) {
            keep[i % n] = true;
            stack.push((a, i));
            stack.push((i, b));
        }
    }
}

// Indices kept from a closed ring (no repeated end point); anchors are point 0 and the point farthest from it.
pub fn simplify_ring(pts: &[[f64; 2]], tol: f64) -> Vec<usize> {
    let n = pts.len();
    if tol <= 0.0 || n < 4 {
        return (0..n).collect();
    }
    let d = |k: usize| (pts[k][0] - pts[0][0]).hypot(pts[k][1] - pts[0][1]);
    let far = (1..n).max_by(|&i, &j| d(i).total_cmp(&d(j))).unwrap_or(0);
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[far] = true;
    mark(pts, 0, far, tol, &mut keep);
    mark(pts, far, n, tol, &mut keep);
    (0..n).filter(|&i| keep[i]).collect()
}

#[derive(Clone, Debug, Default)]
pub struct Banded {
    lo_y: f64,
    band_h: f64,
    lo_x: f64,
    hi_x: f64,
    bands: Vec<Vec<[f64; 4]>>,
}

impl Banded {
    // Edges as [x1, y1, x2, y2]; about sqrt(n) horizontal bands keeps each test short.
    pub fn new(edges: Vec<[f64; 4]>) -> Self {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for e in &edges {
            lo = [lo[0].min(e[0]).min(e[2]), lo[1].min(e[1]).min(e[3])];
            hi = [hi[0].max(e[0]).max(e[2]), hi[1].max(e[1]).max(e[3])];
        }
        if edges.is_empty() {
            return Self::default();
        }
        let count = ((edges.len() as f64).sqrt() as usize).clamp(1, 4096);
        let band_h = ((hi[1] - lo[1]) / count as f64).max(1e-9);
        let mut bands = vec![Vec::new(); count];
        for e in edges {
            let a = ((e[1].min(e[3]) - lo[1]) / band_h) as usize;
            let b = ((e[1].max(e[3]) - lo[1]) / band_h) as usize;
            for band in &mut bands[a.min(count - 1)..=b.min(count - 1)] {
                band.push(e);
            }
        }
        Self {
            lo_y: lo[1],
            band_h,
            lo_x: lo[0],
            hi_x: hi[0],
            bands,
        }
    }

    pub fn from_rings(rings: &[Vec<[f64; 2]>]) -> Self {
        let edges = rings
            .iter()
            .flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()])))
            .map(|(a, b)| [a[0], a[1], b[0], b[1]])
            .collect();
        Self::new(edges)
    }

    // Even-odd crossing count over the edges of one band.
    pub fn contains(&self, p: [f64; 2]) -> bool {
        if self.bands.is_empty() || p[0] < self.lo_x || p[0] > self.hi_x || p[1] < self.lo_y {
            return false;
        }
        let Some(band) = self.bands.get(((p[1] - self.lo_y) / self.band_h) as usize) else {
            return false;
        };
        let mut inside = false;
        for e in band {
            if (e[1] > p[1]) != (e[3] > p[1]) {
                let x = e[0] + (p[1] - e[1]) / (e[3] - e[1]) * (e[2] - e[0]);
                if p[0] < x {
                    inside = !inside;
                }
            }
        }
        inside
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, s: f64) -> Vec<[f64; 2]> {
        vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
    }

    #[test]
    fn banded_test_sees_holes_and_simplify_drops_wobble() {
        let area = Banded::from_rings(&[square(0.0, 0.0, 100.0), square(40.0, 40.0, 20.0)]);
        assert!(area.contains([10.0, 10.0]) && area.contains([90.0, 55.0]));
        assert!(!area.contains([50.0, 50.0]) && !area.contains([150.0, 50.0]));
        assert!(!Banded::new(Vec::new()).contains([0.0, 0.0]));

        // 1000 x 1000 square, a point every 10, every other one 1 off the edge
        let mut pts = Vec::new();
        for side in 0..4 {
            for k in 0..100 {
                let (s, w) = (10.0 * k as f64, (k % 2) as f64);
                pts.push(match side {
                    0 => [s, w],
                    1 => [1000.0 - w, s],
                    2 => [1000.0 - s, 1000.0 - w],
                    _ => [w, 1000.0 - s],
                });
            }
        }
        assert_eq!(simplify_ring(&pts, 4.0), vec![0, 100, 200, 300]);
        assert_eq!(simplify_ring(&pts, 0.0).len(), 400);
    }
}
