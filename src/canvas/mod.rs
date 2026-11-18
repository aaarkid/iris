pub mod grid;
pub mod layer;
pub mod outline;
pub mod paint;
pub mod scalebar;
pub mod tiles;

pub use grid::{draw_grid, grid_step};
pub use layer::{Area, Layer, LayerBuilder};
pub use outline::{simplify_ring, Banded};
pub use paint::{paint_fills, paint_layer, paint_strokes};
pub use scalebar::{ScaleBar, Unit, KILOMETRES, METRES, METRIC};
pub use tiles::{FillChunk, StrokeRun, P2};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_bar_picks_the_longest_fit_in_any_unit_list() {
        let bar = ScaleBar::default();
        assert_eq!(bar.pick(2.0), Some((100.0, "50 m".to_owned())));
        assert_eq!(bar.pick(0.16), Some((160.0, "1 km".to_owned())));
        assert_eq!(bar.pick(400.0).unwrap().1, "1 m");
        const FEET: Unit = Unit {
            name: "ft",
            size: 0.3048,
            steps: &[1.0, 10.0, 100.0],
        };
        const MILES: Unit = Unit {
            name: "mi",
            size: 1609.344,
            steps: &[0.5, 1.0, 5.0],
        };
        let custom = ScaleBar {
            units: &[FEET, MILES],
            ..ScaleBar::default()
        };
        assert_eq!(custom.pick(0.1).unwrap().1, "0.5 mi");
        assert_eq!(custom.pick(1.0).unwrap().1, "100 ft");
        assert_eq!(
            (grid_step(1.0, 120.0), grid_step(12.0, 120.0)),
            (200.0, 10.0)
        );
    }
}
