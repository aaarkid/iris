pub mod button;
pub mod callout;
pub mod checkbox;
pub mod collapsing;
pub mod dialog;
pub mod drag;
pub mod edit;
pub mod kv;
pub mod log;
pub mod meter;
pub mod picker;
pub mod popup;
pub mod scroll;
pub mod scrubber;
pub mod slider;
pub mod splitter;
pub mod table;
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
pub use log::{Level, LogLine, LogView};
pub use meter::{bar_meter, bipolar_meter, Grow, PeakHold};
pub use picker::{Picker, PickerEvent};
pub use popup::{ContextMenu, Dropdown};
pub use scroll::ScrollArea;
pub use scrubber::{mmss, scrubber, Mark, ScrubResponse, Span};
pub use slider::slider;
pub use splitter::{SplitAxis, Splitter};
pub use table::{Column, Table, TableResponse};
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

    #[test]
    fn splitter_keeps_minimums_and_scroll_thumb_tracks_offset() {
        use super::splitter::{split, SplitAxis, HANDLE};
        use crate::geom::Rect;
        let r = Rect::new(0.0, 0.0, 408.0, 100.0);
        let (a, h, b) = split(r, SplitAxis::Columns, 0.05, 100.0, 50.0);
        assert_eq!((a.w, h.x, b.w), (100.0, 100.0, 400.0 - 100.0));
        let (a, _, b) = split(r, SplitAxis::Columns, 0.99, 100.0, 50.0);
        assert_eq!((a.w, b.w), (350.0, 50.0));
        assert_eq!(a.w + HANDLE + b.w, r.w);
        let track = Rect::new(0.0, 0.0, 10.0, 200.0);
        let t = super::scroll::thumb(track, 200.0, 800.0, 300.0);
        assert_eq!((t.h, t.y), (50.0, 75.0));
    }

    #[test]
    fn table_sorts_numbers_numerically_and_log_filters() {
        let rows: Vec<Vec<String>> = [["b", "10"], ["a", "9"], ["C", "100"]]
            .iter()
            .map(|r| r.iter().map(|s| s.to_string()).collect())
            .collect();
        assert_eq!(super::table::sort_order(&rows, 1, true), vec![1, 0, 2]);
        assert_eq!(super::table::sort_order(&rows, 0, false), vec![2, 0, 1]);
        let mut log = super::LogView::new(3);
        for (l, t) in [
            (super::Level::Info, "boot"),
            (super::Level::Warn, "disk low"),
            (super::Level::Error, "disk gone"),
            (super::Level::Debug, "tick"),
        ] {
            log.push(l, t);
        }
        assert_eq!(log.len(), 3);
        log.min_level = super::Level::Warn;
        assert_eq!(log.visible(), vec![0, 1]);
        log.filter = super::TextInput::new("GONE");
        assert_eq!(log.visible(), vec![1]);
    }
}
