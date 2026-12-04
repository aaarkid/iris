pub mod button;
pub mod callout;
pub mod checkbox;
pub mod collapsing;
pub mod dialog;
pub mod drag;
pub mod edit;
pub mod kv;
pub mod meter;
pub mod picker;
pub mod popup;
pub mod scrubber;
pub mod slider;
pub mod tabs;
pub mod text_input;
pub mod tooltip;
pub mod tree;

pub use button::{button, close_button, toggle};
pub use callout::{callout, callout_height};
pub use checkbox::checkbox;
pub use collapsing::collapsing;
pub use dialog::{Dialog, DialogResult};
pub use drag::{drag_value, DragOpts};
pub use edit::LineEdit;
pub use kv::{kv_rows, Tone};
pub use meter::{bar_meter, bipolar_meter, Grow, PeakHold};
pub use picker::{Picker, PickerEvent};
pub use popup::{ContextMenu, Dropdown};
pub use scrubber::{mmss, scrubber, Mark, ScrubResponse, Span};
pub use slider::slider;
pub use tabs::segmented;
pub use text_input::{TextInput, TextResponse};
pub use tree::{SideTree, TreeEvent, TreeItem, TreeRow};

#[cfg(test)]
mod tests {
    use super::picker::filter;
    use super::PeakHold;

    #[test]
    fn filter_needs_every_term_and_peak_falls_after_hold() {
        let items = ["Alpha one", "beta", "Alphabet two"];
        assert_eq!(filter("", &items), vec![0, 1, 2]);
        assert_eq!(filter("ALPHA t", &items), vec![2]);
        let mut p = PeakHold::new(1.0, 2.0);
        p.update(5.0, 0.1);
        assert_eq!(p.update(1.0, 0.5), 5.0);
        assert_eq!(p.update(1.0, 0.5), 5.0);
        assert_eq!(p.update(1.0, 0.5), 4.0);
        assert_eq!(p.update(3.9, 10.0), 3.9);
    }
}
