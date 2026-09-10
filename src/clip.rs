use crate::geom::{Rect, Vec2};

// Liang-Barsky: shrink the parametric range [t0, t1] against each slab.
pub fn clip_segment(a: Vec2, b: Vec2, r: &Rect) -> Option<(Vec2, Vec2)> {
    let d = b - a;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    let slabs = [
        (-d.x, a.x - r.x),
        (d.x, r.right() - a.x),
        (-d.y, a.y - r.y),
        (d.y, r.bottom() - a.y),
    ];
    for (p, q) in slabs {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let t = q / p;
        if p < 0.0 {
            if t > t1 {
                return None;
            }
            t0 = t0.max(t);
        } else {
            if t < t0 {
                return None;
            }
            t1 = t1.min(t);
        }
    }
    Some((a + d * t0, a + d * t1))
}

pub fn signed_area(poly: &[Vec2]) -> f32 {
    let n = poly.len();
    (0..n)
        .map(|i| poly[i].cross(poly[(i + 1) % n]))
        .sum::<f32>()
        * 0.5
}

pub fn rect_polygon(r: &Rect) -> [Vec2; 4] {
    [
        Vec2::new(r.x, r.y),
        Vec2::new(r.right(), r.y),
        Vec2::new(r.right(), r.bottom()),
        Vec2::new(r.x, r.bottom()),
    ]
}

// Sutherland-Hodgman; `clip` must be convex, either winding.
pub fn clip_convex(subject: &[Vec2], clip: &[Vec2]) -> Vec<Vec2> {
    if subject.len() < 3 || clip.len() < 3 {
        return Vec::new();
    }
    let sign = signed_area(clip).signum();
    let mut out = subject.to_vec();
    let mut buf = Vec::with_capacity(out.len() + clip.len());
    for i in 0..clip.len() {
        let e0 = clip[i];
        let e = clip[(i + 1) % clip.len()] - e0;
        let side = |p: Vec2| e.cross(p - e0) * sign;
        buf.clear();
        for j in 0..out.len() {
            let a = out[j];
            let b = out[(j + 1) % out.len()];
            let (sa, sb) = (side(a), side(b));
            if sa >= 0.0 {
                buf.push(a);
            }
            // Strict crossing only, so a cut through a vertex does not duplicate it.
            if (sa > 0.0 && sb < 0.0) || (sa < 0.0 && sb > 0.0) {
                buf.push(a.lerp(b, sa / (sa - sb)));
            }
        }
        std::mem::swap(&mut out, &mut buf);
        if out.len() < 3 {
            return Vec::new();
        }
    }
    out
}

pub fn clip_polygon_rect(subject: &[Vec2], r: &Rect) -> Vec<Vec2> {
    clip_convex(subject, &rect_polygon(r))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_crossing_rect_is_trimmed_to_edges() {
        let r = Rect::new(0.0, 0.0, 10.0, 10.0);
        let (a, b) = clip_segment(Vec2::new(-5.0, 5.0), Vec2::new(15.0, 5.0), &r).unwrap();
        assert_eq!((a, b), (Vec2::new(0.0, 5.0), Vec2::new(10.0, 5.0)));
        assert!(clip_segment(Vec2::new(-5.0, -1.0), Vec2::new(15.0, -1.0), &r).is_none());
    }

    #[test]
    fn triangle_clipped_by_rect_keeps_inside_area() {
        let r = Rect::new(0.0, 0.0, 10.0, 10.0);
        let tri = [
            Vec2::new(-5.0, -5.0),
            Vec2::new(15.0, -5.0),
            Vec2::new(-5.0, 15.0),
        ];
        let out = clip_polygon_rect(&tri, &r);
        assert!((signed_area(&out).abs() - 50.0).abs() < 1e-3);
    }
}
