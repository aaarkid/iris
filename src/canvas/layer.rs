use lyon_tessellation::FillTessellator;

use super::outline::{simplify_ring, Banded};
use super::tiles::{self, FillChunk, StrokeRun, Tiles, P2};
use crate::color::Color;

#[derive(Clone, Debug)]
pub struct Area {
    pub label: String,
    pub lo: P2,
    pub hi: P2,
    pub shape: Banded,
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub name: String,
    pub fill: Color,
    pub stroke: Color,
    pub visible: bool,
    pub fills: Vec<FillChunk>,
    pub strokes: Vec<StrokeRun>,
    pub areas: Vec<Area>,
    pub failed: usize,
}

impl Layer {
    // Topmost (last added) area first.
    pub fn hit(&self, p: [f64; 2]) -> Option<&Area> {
        let q = [p[0] as f32, p[1] as f32];
        self.areas
            .iter()
            .rev()
            .filter(|a| tiles::overlaps(a.lo, a.hi, q, q))
            .find(|a| a.shape.contains(p))
    }

    pub fn bounds(&self) -> Option<(P2, P2)> {
        let boxes = self
            .fills
            .iter()
            .map(|c| (c.lo, c.hi))
            .chain(self.strokes.iter().map(|r| (r.lo, r.hi)));
        let pts: Vec<P2> = boxes.flat_map(|(lo, hi)| [lo, hi]).collect();
        (!pts.is_empty()).then(|| tiles::bounds(&pts))
    }
}

pub struct LayerBuilder {
    layer: Layer,
    tiles: Tiles,
    tess: FillTessellator,
    tolerance: f64,
}

impl LayerBuilder {
    pub fn new(name: &str, fill: Color, stroke: Color) -> Self {
        Self {
            layer: Layer {
                name: name.to_owned(),
                fill,
                stroke,
                visible: true,
                fills: Vec::new(),
                strokes: Vec::new(),
                areas: Vec::new(),
                failed: 0,
            },
            tiles: Tiles::new(500.0),
            tess: FillTessellator::new(),
            tolerance: 0.0,
        }
    }

    pub fn tile_size(mut self, size: f64) -> Self {
        self.tiles = Tiles::new(size);
        self
    }

    pub fn simplify(mut self, tolerance: f64) -> Self {
        self.tolerance = tolerance;
        self
    }

    // Rings without the repeated end point; the first is the outer boundary.
    pub fn polygon(&mut self, rings: &[Vec<[f64; 2]>], label: &str) {
        let rings: Vec<Vec<[f64; 2]>> = rings
            .iter()
            .map(|r| {
                let r = strip_closing(r);
                simplify_ring(r, self.tolerance)
                    .into_iter()
                    .map(|i| r[i])
                    .collect()
            })
            .collect();
        if rings.first().is_none_or(|r: &Vec<_>| r.len() < 3) {
            return;
        }
        let rings: Vec<Vec<[f64; 2]>> = rings.into_iter().filter(|r| r.len() >= 3).collect();
        let flat: Vec<Vec<P2>> = rings.iter().map(|r| to_f32(r)).collect();
        if !tiles::tessellate(&mut self.tess, &flat, &mut self.tiles) {
            self.layer.failed += 1;
        }
        for ring in &flat {
            tiles::runs(ring, true, &mut self.layer.strokes);
        }
        let (lo, hi) = tiles::bounds(&flat[0]);
        self.layer.areas.push(Area {
            label: label.to_owned(),
            lo,
            hi,
            shape: Banded::from_rings(&rings),
        });
    }

    pub fn line(&mut self, pts: &[[f64; 2]]) {
        tiles::runs(&to_f32(pts), false, &mut self.layer.strokes);
    }

    pub fn build(mut self) -> Layer {
        self.layer.fills = self.tiles.into_chunks();
        self.layer
    }
}

fn strip_closing(r: &[[f64; 2]]) -> &[[f64; 2]] {
    match r {
        [first, .., last] if first == last => &r[..r.len() - 1],
        _ => r,
    }
}

fn to_f32(pts: &[[f64; 2]]) -> Vec<P2> {
    pts.iter().map(|p| [p[0] as f32, p[1] as f32]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polygon_with_hole_fills_outlines_and_hits() {
        let sq = |x: f64, s: f64| vec![[x, x], [x + s, x], [x + s, x + s], [x, x + s], [x, x]];
        let mut b = LayerBuilder::new("a", Color::WHITE, Color::WHITE).tile_size(25.0);
        b.polygon(&[sq(0.0, 100.0), sq(40.0, 20.0)], "lot");
        b.line(&(0..150).map(|i| [i as f64, 0.0]).collect::<Vec<_>>());
        let layer = b.build();
        let area: f32 = layer
            .fills
            .iter()
            .flat_map(|c| c.verts.as_chunks::<3>().0)
            .map(|t| {
                ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1])
                    - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0]))
                    .abs()
                    * 0.5
            })
            .sum();
        assert!((area - 9600.0).abs() < 1e-2, "{area}");
        assert!(layer.fills.len() > 1);
        // two closed rings of 5 points, then the line cut into 3 joined runs
        let lens: Vec<usize> = layer.strokes.iter().map(|r| r.pts.len()).collect();
        assert_eq!(lens, vec![5, 5, 65, 65, 22]);
        assert_eq!(layer.strokes[2].pts[64], layer.strokes[3].pts[0]);
        assert_eq!(
            layer.hit([10.0, 10.0]).map(|a| a.label.as_str()),
            Some("lot")
        );
        assert!(layer.hit([50.0, 50.0]).is_none());
    }
}
