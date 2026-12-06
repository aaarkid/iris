pub mod heatmap;
pub mod ring;
pub mod scale;
pub mod strip;
pub mod xy;

pub use heatmap::{lut, Heatmap};
pub use ring::{Bucket, BucketStore};
pub use scale::{nice_ceil, AutoScale};
pub use strip::{RangeMode, StripChart};
pub use xy::{sparkline, Series, Style, XyPlot};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_decimate_and_autoscale_steps_with_hysteresis() {
        let mut store = BucketStore::new(1, 8.0, 1.0);
        for (t, v) in [3.0, 1.0, 4.0, 1.0, 5.0, 9.0, 2.0, 6.0]
            .into_iter()
            .enumerate()
        {
            store.push(t as f64, &[v]);
        }
        let b = Bucket::new;
        assert_eq!(
            store.columns(0, 8.0, 8.0, 4),
            vec![b(1., 3.), b(1., 4.), b(5., 9.), b(2., 6.)]
        );
        assert_eq!(store.peak_abs(0), 9.0);

        assert_eq!(
            (nice_ceil(0.3), nice_ceil(1000.0), nice_ceil(4.1)),
            (0.5, 1000.0, 5.0)
        );
        let mut s = AutoScale::new(1.0);
        // 1.7 / 0.8 = 2.125 rounds to 5, which is not below 2, so the scale holds.
        for (peak, want) in [
            (1.1, 2.0),
            (1.7, 2.0),
            (0.79, 1.0),
            (7.0, 10.0),
            (3.9, 5.0),
            (0.0, 1.0),
        ] {
            assert_eq!(s.update(peak), want, "peak {peak}");
        }
    }
}
