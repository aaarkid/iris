use std::collections::BTreeMap;

use lyon_tessellation::geom::point;
use lyon_tessellation::path::Path;
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, VertexBuffers,
};

pub type P2 = [f32; 2];

// Multiple of 3 under the u16 index range and macroquad's 5000-index draw call.
pub const MAX_CHUNK_VERTS: usize = 4998;
pub const STROKE_RUN: usize = 64;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FillChunk {
    pub lo: P2,
    pub hi: P2,
    pub verts: Vec<P2>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StrokeRun {
    pub lo: P2,
    pub hi: P2,
    pub pts: Vec<P2>,
}

pub fn bounds(pts: &[P2]) -> (P2, P2) {
    let mut lo = [f32::INFINITY; 2];
    let mut hi = [f32::NEG_INFINITY; 2];
    for p in pts {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    (lo, hi)
}

pub fn overlaps(lo: P2, hi: P2, view_lo: P2, view_hi: P2) -> bool {
    lo[0] <= view_hi[0] && hi[0] >= view_lo[0] && lo[1] <= view_hi[1] && hi[1] >= view_lo[1]
}

#[derive(Clone, Debug)]
pub struct Tiles {
    size: f64,
    by_tile: BTreeMap<(i32, i32), Vec<P2>>,
}

impl Tiles {
    pub fn new(size: f64) -> Self {
        Self {
            size: if size > 0.0 { size } else { 500.0 },
            by_tile: BTreeMap::new(),
        }
    }

    // Keyed by the centroid, so a triangle lands in exactly one tile.
    pub fn add(&mut self, tri: [P2; 3]) {
        let cx = f64::from(tri[0][0] + tri[1][0] + tri[2][0]) / 3.0;
        let cy = f64::from(tri[0][1] + tri[1][1] + tri[2][1]) / 3.0;
        let key = (
            (cx / self.size).floor() as i32,
            (cy / self.size).floor() as i32,
        );
        self.by_tile.entry(key).or_default().extend(tri);
    }

    pub fn into_chunks(self) -> Vec<FillChunk> {
        let mut out = Vec::new();
        for verts in self.by_tile.into_values() {
            for part in verts.chunks(MAX_CHUNK_VERTS) {
                let (lo, hi) = bounds(part);
                out.push(FillChunk {
                    lo,
                    hi,
                    verts: part.to_vec(),
                });
            }
        }
        out
    }
}

// Even-odd, so inner rings cut holes whatever their winding.
pub fn tessellate(tess: &mut FillTessellator, rings: &[Vec<P2>], tiles: &mut Tiles) -> bool {
    let mut b = Path::builder();
    for ring in rings.iter().filter(|r| r.len() >= 3) {
        b.begin(point(ring[0][0], ring[0][1]));
        for p in &ring[1..] {
            b.line_to(point(p[0], p[1]));
        }
        b.end(true);
    }
    let path = b.build();
    let mut buf: VertexBuffers<P2, u32> = VertexBuffers::new();
    let options = FillOptions::default().with_fill_rule(FillRule::EvenOdd);
    let mut out = BuffersBuilder::new(&mut buf, |v: FillVertex| v.position().to_array());
    if tess.tessellate_path(&path, &options, &mut out).is_err() {
        return false;
    }
    for t in buf.indices.as_chunks::<3>().0 {
        let v = |i: u32| buf.vertices[i as usize];
        tiles.add([v(t[0]), v(t[1]), v(t[2])]);
    }
    true
}

// Consecutive runs share their end points so joins leave no gap.
pub fn runs(pts: &[P2], closed: bool, out: &mut Vec<StrokeRun>) {
    let mut all = pts.to_vec();
    if closed && pts.len() > 2 {
        all.push(pts[0]);
    }
    let mut start = 0;
    while start + 1 < all.len() {
        let end = (start + STROKE_RUN).min(all.len() - 1);
        let part = &all[start..=end];
        let (lo, hi) = bounds(part);
        out.push(StrokeRun {
            lo,
            hi,
            pts: part.to_vec(),
        });
        start = end;
    }
}
