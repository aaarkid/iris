use std::collections::VecDeque;

use super::button::toggle;
use super::picker::matches;
use super::scroll::ScrollArea;
use super::tabs::segmented;
use super::text_input::TextInput;
use crate::color::Color;
use crate::geom::{Rect, Vec2};
use crate::layout::{self, Size};
use crate::text;
use crate::theme::Theme;
use crate::ui::{Id, Ui};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Debug,
    #[default]
    Info,
    Warn,
    Error,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::Debug, Level::Info, Level::Warn, Level::Error];

    pub fn tag(self) -> &'static str {
        match self {
            Level::Debug => "DBG",
            Level::Info => "INF",
            Level::Warn => "WRN",
            Level::Error => "ERR",
        }
    }

    pub fn color(self, th: &Theme) -> Color {
        match self {
            Level::Debug => th.text_dim,
            Level::Info => th.accent,
            Level::Warn => th.warn,
            Level::Error => th.alarm,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    pub level: Level,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct LogView {
    lines: VecDeque<LogLine>,
    cap: usize,
    pub filter: TextInput,
    pub min_level: Level,
    pub follow: bool,
    scroll: ScrollArea,
}

impl LogView {
    pub fn new(cap: usize) -> Self {
        Self {
            lines: VecDeque::with_capacity(cap.min(4096)),
            cap: cap.max(1),
            filter: TextInput::default(),
            min_level: Level::Debug,
            follow: true,
            scroll: ScrollArea::default(),
        }
    }

    pub fn push(&mut self, level: Level, text: &str) {
        if self.lines.len() == self.cap {
            self.lines.pop_front();
        }
        self.lines.push_back(LogLine {
            level,
            text: text.to_owned(),
        });
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }

    pub fn visible(&self) -> Vec<usize> {
        let q = self.filter.text();
        (0..self.lines.len())
            .filter(|&i| self.lines[i].level >= self.min_level && matches(q, &self.lines[i].text))
            .collect()
    }

    // Scrolling up releases the bottom lock; scrolling back down to the end takes it again.
    pub fn show(&mut self, ui: &mut Ui, id: impl Into<Id>, r: Rect) {
        let base = id.into().0;
        let th = ui.theme.clone();
        let r = r.snapped();
        let (bar, body) = r.split_top(th.button_h);
        let body = body.split_top(th.gap).1;
        let cells = layout::row(
            bar,
            &[Size::Fill(1.0), Size::Px(260.0), Size::Px(120.0)],
            th.gap,
        );
        self.filter.show(ui, base ^ 1, cells[0], "Filter");
        let tags: Vec<&str> = Level::ALL.iter().map(|l| l.tag()).collect();
        let mut lvl = Level::ALL
            .iter()
            .position(|l| *l == self.min_level)
            .unwrap_or(0);
        if segmented(ui, base ^ 2, cells[1], &tags, &mut lvl) {
            self.min_level = Level::ALL[lvl];
        }
        if toggle(ui, base ^ 3, cells[2], "Follow", &mut self.follow).clicked && self.follow {
            self.scroll.scroll_to_bottom();
        }

        let shown = self.visible();
        let line_h = (th.font_small * 1.4).round();
        let wheel = if ui.hovered(body) {
            ui.input.wheel
        } else {
            0.0
        };
        if self.follow && wheel <= 0.0 && !self.scroll.dragging() {
            self.scroll.scroll_to_bottom();
        }
        ui.dl.fill_rect(body, th.surface);
        let view = self.scroll.begin(
            ui,
            base ^ 4,
            body,
            shown.len() as f32 * line_h + 2.0 * th.gap,
        );
        if wheel != 0.0 || self.scroll.dragging() {
            self.follow = self.scroll.at_bottom();
        }
        let first = (self.scroll.offset / line_h).floor() as usize;
        let count = (view.h / line_h).ceil() as usize + 1;
        let (dl, m) = ui.split();
        let tag_w = m.width("WRN", th.font_small) + 2.0 * th.gap;
        for (vis, &li) in shown.iter().enumerate().skip(first).take(count) {
            let line = &self.lines[li];
            let y = view.y + th.gap - self.scroll.offset + vis as f32 * line_h;
            let baseline = (y + (line_h + th.font_small * text::BASELINE) * 0.5).round();
            let x = view.x + th.gap;
            dl.text(
                Vec2::new(x, baseline),
                line.level.tag(),
                th.font_small,
                line.level.color(&th),
            );
            let room = view.right() - x - tag_w - th.gap;
            let s = text::fit_text(m, &line.text, th.font_small, room);
            dl.text(Vec2::new(x + tag_w, baseline), &s, th.font_small, th.text);
        }
        self.scroll.end(ui);
        ui.dl.stroke_rect(body, 1.0, th.line);
    }
}
