mod sim;

use iris::backend::{poll_input, set_clipboard, MqMeasure, Painter};
use iris::layout::{self, PanelFrame, Size};
use iris::plot::{sparkline, RangeMode, Series, StripChart, Style, XyPlot};
use iris::text::{self, Align};
use iris::widgets::{
    self, Column, Dialog, DialogResult, DragOpts, Dropdown, Grow, Level, LogView, Mark, Picker,
    PickerEvent, Span, SplitAxis, Splitter, Table,
};
use iris::{Rect, Theme, Ui};
use macroquad::color::Color as MqColor;
use macroquad::window::{clear_background, next_frame, Conf};
use sim::{EventKind, Sim, FULL, HISTORY_S, RATE_HZ, WAVES};

const WINDOWS: [(&str, f64); 3] = [("10 s", 10.0), ("30 s", 30.0), ("60 s", 60.0)];
const VIEWS: [&str; 2] = ["Live", "Events"];

struct App {
    ui: Ui,
    theme: Theme,
    painter: Painter,
    sim: Sim,
    charts: Vec<StripChart>,
    xy: XyPlot,
    table: Table,
    log: LogView,
    window: usize,
    window_menu: Dropdown,
    view: usize,
    selected: usize,
    picker: Picker,
    dialog: Dialog,
    signal_open: bool,
    view_t: Option<f64>,
    main_split: Splitter,
    side_split: Splitter,
    live_split: Splitter,
    analysis_split: Splitter,
    events_split: Splitter,
    laid_out: bool,
    next_stats: f64,
}

impl App {
    fn new() -> Self {
        let theme = Theme {
            header_h: 64.0,
            ..Theme::DARK
        };
        let mut table = Table::new(vec![
            Column::new("Time", 150.0),
            Column::new("Channel", 140.0),
            Column::new("Event", 170.0),
            Column::new("Value", 120.0),
        ]);
        table.sort = Some((0, false));
        let mut main_split = Splitter::new(SplitAxis::Columns, 0.73);
        main_split.min = (700.0, 380.0);
        Self {
            ui: Ui::new(theme.clone(), MqMeasure::default()),
            theme,
            painter: Painter::new(),
            sim: Sim::new(),
            charts: (0..3)
                .map(|_| StripChart::new(10.0, RangeMode::Symmetric, 0.5))
                .collect(),
            xy: XyPlot::default(),
            table,
            log: LogView::new(400),
            window: 0,
            window_menu: Dropdown::default(),
            view: 0,
            selected: 2,
            picker: Picker::default(),
            dialog: Dialog::default(),
            signal_open: true,
            view_t: None,
            main_split,
            side_split: Splitter::new(SplitAxis::Rows, 0.45),
            live_split: Splitter::new(SplitAxis::Columns, 0.5),
            analysis_split: Splitter::new(SplitAxis::Rows, 0.5),
            events_split: Splitter::new(SplitAxis::Rows, 0.5),
            laid_out: false,
            next_stats: 5.0,
        }
    }

    fn shown_t(&self) -> f64 {
        self.view_t.unwrap_or(self.sim.t)
    }

    fn panel(&mut self, r: Rect, title: &str) -> Rect {
        let frame = PanelFrame::new(r, &self.theme, false);
        let (dl, m) = self.ui.split();
        frame.draw(dl, &self.theme, m, title);
        frame.body
    }

    fn label(&mut self, r: Rect, s: &str, align: Align) {
        let size = self.theme.font_small;
        let (dl, m) = self.ui.split();
        let s = text::fit_text(m, s, size, r.w).into_owned();
        let at = text::place(m, &s, size, r, align);
        dl.text(at, &s, size, self.theme.text_dim);
    }

    fn drain_events(&mut self) {
        for e in std::mem::take(&mut self.sim.fresh) {
            let name = self.sim.channels[e.channel].name;
            let (level, line) = match e.kind {
                EventKind::Spike if e.value.abs() >= 1.75 => (
                    Level::Error,
                    format!("channel {name} clipped at {:+.2}", e.value),
                ),
                EventKind::Spike => (Level::Warn, format!("channel {name} spike {:+.2}", e.value)),
                EventKind::Waveform => {
                    let wave = WAVES[self.sim.channels[e.channel].wave];
                    (
                        Level::Info,
                        format!("channel {name} waveform set to {wave}"),
                    )
                }
                EventKind::Pause => (Level::Debug, "capture paused".to_owned()),
                EventKind::Resume => (Level::Debug, "capture resumed".to_owned()),
            };
            self.log
                .push(level, &format!("{} {line}", widgets::mmss(e.t)));
        }
        if self.sim.t >= self.next_stats {
            let line = format!(
                "{} {RATE_HZ:.0} Hz, {} samples, {} events in view",
                widgets::mmss(self.sim.t),
                self.sim.samples,
                self.sim.events.len()
            );
            self.log.push(Level::Debug, &line);
            self.next_stats += 5.0;
        }
    }

    fn top_bar(&mut self, r: Rect) {
        let th = self.theme.clone();
        {
            let (dl, m) = self.ui.split();
            dl.fill_rect(r, th.surface);
            dl.hline(r.x, r.right(), r.bottom() - 1.0, 1.0, th.line);
            let at = text::place(
                m,
                "iris",
                th.font_title,
                r.inset_xy(th.pad, 0.0),
                Align::Start,
            );
            dl.text(at, "iris", th.font_title, th.text);
        }
        let bar = r.inset_xy(th.pad, ((r.h - th.button_h) * 0.5).floor());
        let reset_w = layout::button_width(self.ui.measure(), &th, "Reset");
        let cells = layout::row_from_right(bar, &[reset_w, 150.0, 260.0], th.gap);
        widgets::segmented(&mut self.ui, "view", cells[2], &VIEWS, &mut self.view);
        let labels: Vec<&str> = WINDOWS.iter().map(|w| w.0).collect();
        if self
            .window_menu
            .show(&mut self.ui, "window", cells[1], &labels, &mut self.window)
        {
            for c in &mut self.charts {
                c.window = WINDOWS[self.window].1;
            }
        }
        let reset = widgets::button(&mut self.ui, "reset", cells[0], "Reset");
        self.ui.tip(&reset, "Clear history, events and peaks");
        if reset.clicked {
            self.dialog.open = true;
        }
    }

    fn signals(&mut self, r: Rect) {
        let body = self.panel(r, "Signals");
        let now = self.shown_t();
        let rows = layout::col(body, &[Size::Fill(1.0); 3], self.theme.gap * 2.0);
        for (i, row) in rows.into_iter().enumerate() {
            let (head, plot) = row.split_top(self.theme.font_small + self.theme.gap * 2.0);
            let (spark, name) = head.split_right(140.0);
            let ch = &self.sim.channels[i];
            let head_text = format!("{}  {}  {:.2} Hz", ch.name, WAVES[ch.wave], ch.freq);
            self.label(name, &head_text, Align::Start);
            let color = self.theme.series_color(i);
            let recent = self.sim.recent(i, 400);
            let spark = spark.inset_xy(0.0, 4.0);
            self.ui.dl.fill_rect(spark, self.theme.surface);
            sparkline(&mut self.ui.dl, spark, &recent, color);
            let (dl, m) = self.ui.split();
            self.charts[i].draw(
                dl,
                &self.theme,
                m,
                plot,
                &self.sim.store,
                &[(i, color)],
                now,
            );
        }
    }

    fn phase(&mut self, r: Rect) {
        let body = self.panel(r, "Phase  A / B / C");
        let (a, b, c) = (
            self.sim.recent(0, 400),
            self.sim.recent(1, 400),
            self.sim.recent(2, 400),
        );
        let ab: Vec<[f64; 2]> = a
            .iter()
            .zip(&b)
            .map(|(x, y)| [f64::from(*x), f64::from(*y)])
            .collect();
        let ac: Vec<[f64; 2]> = a
            .iter()
            .zip(&c)
            .step_by(8)
            .map(|(x, y)| [f64::from(*x), f64::from(*y)])
            .collect();
        let series = [
            Series {
                name: "A/B",
                points: &ab,
                color: self.theme.series_color(1),
                style: Style::Line,
            },
            Series {
                name: "A/C",
                points: &ac,
                color: self.theme.series_color(2),
                style: Style::Scatter,
            },
        ];
        self.xy.show(&mut self.ui, body, &series);
    }

    fn spectrum(&mut self, r: Rect) {
        self.sim.heat_channel = self.selected;
        let title = format!("Spectrum {}  0-6 Hz", self.sim.channels[self.selected].name);
        let body = self.panel(r, &title);
        self.sim.heat.draw(&mut self.ui.dl, body);
        self.ui.dl.stroke_rect(body, 1.0, self.theme.line);
    }

    fn events(&mut self, r: Rect) {
        let (top, bottom) = self.events_split.show(&mut self.ui, "events_split", r);
        let body = self.panel(top, "Events");
        let rows: Vec<Vec<String>> = self
            .sim
            .events
            .iter()
            .map(|e| {
                let tenth = ((e.t.fract() * 10.0) as u32).min(9);
                vec![
                    format!("{}.{tenth}", widgets::mmss(e.t)),
                    self.sim.channels[e.channel].name.to_owned(),
                    e.kind.label().to_owned(),
                    format!("{:+.2}", e.value),
                ]
            })
            .collect();
        self.table.show(&mut self.ui, "table", body, &rows);
        let body = self.panel(bottom, "Log");
        self.log.show(&mut self.ui, "log", body);
    }

    fn meters(&mut self, r: Rect) {
        let th = self.theme.clone();
        let body = self.panel(r, "Levels");
        let (names, bars) = body.split_bottom(th.font_small + th.gap);
        let cols = layout::row(bars, &[Size::Fill(1.0); 6], th.gap * 2.0);
        let name_cols = layout::row(names, &[Size::Fill(1.0); 6], th.gap * 2.0);
        for (i, ch) in self.sim.channels.iter().enumerate() {
            let dl = &mut self.ui.dl;
            widgets::bar_meter(
                dl,
                &th,
                cols[i],
                ch.last.abs(),
                Some(ch.level.value),
                FULL,
                Grow::Up,
            );
            let peaks = (-ch.low.value, ch.high.value);
            widgets::bipolar_meter(dl, &th, cols[i + 3], ch.last, Some(peaks), FULL, Grow::Up);
        }
        for (i, cell) in name_cols.iter().enumerate() {
            let name = self.sim.channels[i % 3].name;
            let s = if i < 3 {
                format!("|{name}|")
            } else {
                name.to_owned()
            };
            self.label(*cell, &s, Align::Center);
        }
    }

    fn labelled_drag(&mut self, r: Rect, id: &str, name: &str, value: f64, opts: DragOpts) -> f64 {
        let (label, field) = r.split_left((r.w * 0.42).round());
        self.label(label, name, Align::Start);
        let mut v = value;
        widgets::drag_value(&mut self.ui, id, field, &mut v, opts);
        v
    }

    fn controls_height(&self) -> f32 {
        let th = &self.theme;
        let rows = if self.signal_open { 5.0 } else { 3.0 };
        th.header_h + 2.0 * th.pad + rows * th.button_h + (rows - 1.0) * th.gap
    }

    fn controls(&mut self, r: Rect) {
        let th = self.theme.clone();
        let body = self.panel(r, "Channel");
        let rows = layout::col(body, &[Size::Px(th.button_h); 5], th.gap);
        let names: Vec<&str> = self.sim.channels.iter().map(|c| c.name).collect();
        widgets::segmented(&mut self.ui, "channel", rows[0], &names, &mut self.selected);
        let sel = self.selected;
        let wave_label = format!("Waveform: {}", WAVES[self.sim.channels[sel].wave]);
        let pick = widgets::button(&mut self.ui, "wave", rows[1], &wave_label);
        self.ui.tip(&pick, "Choose a waveform");
        if pick.clicked {
            self.picker.open();
        }
        widgets::collapsing(
            &mut self.ui,
            "signal",
            rows[2],
            "Signal",
            &mut self.signal_open,
        );
        if !self.signal_open {
            return;
        }
        let gap = th.gap * 2.0;
        let a = layout::row(rows[3], &[Size::Fill(1.0); 2], gap);
        let b = layout::row(rows[4], &[Size::Fill(1.0); 2], gap);
        let opts = |speed, max, precision| DragOpts {
            speed,
            min: 0.0,
            max,
            precision,
        };
        let ch = &self.sim.channels[sel];
        let (freq, amp) = (ch.freq, ch.amp);
        self.sim.channels[sel].freq =
            self.labelled_drag(a[0], "freq", "Hz", freq, opts(0.01, 5.0, 2));
        self.sim.channels[sel].amp =
            self.labelled_drag(a[1], "amp", "Amp", amp, opts(0.005, 1.5, 2));
        self.sim.noise =
            self.labelled_drag(b[0], "noise", "Noise", self.sim.noise, opts(0.002, 0.5, 3));
        let glitch = widgets::checkbox(
            &mut self.ui,
            "glitch",
            b[1],
            "Glitches",
            &mut self.sim.glitches,
        );
        self.ui.tip(&glitch, "Inject short full-scale spikes");
    }

    fn timeline(&mut self, r: Rect) {
        let range = ((self.sim.t - HISTORY_S).max(0.0), self.sim.t.max(1.0));
        let marks: Vec<Mark> = self
            .sim
            .events
            .iter()
            .map(|e| {
                let (color, span) = match e.kind {
                    EventKind::Spike => (self.theme.series_color(e.channel), Span::Above),
                    EventKind::Waveform => (self.theme.series_color(e.channel), Span::Across),
                    EventKind::Pause => (self.theme.text_dim, Span::Below),
                    EventKind::Resume => (self.theme.text_dim, Span::Tall),
                };
                Mark {
                    t: e.t,
                    color,
                    span,
                }
            })
            .collect();
        let playing = !self.sim.paused;
        let t = self.shown_t();
        let resp = widgets::scrubber(&mut self.ui, "scrub", r, playing, t, range, &marks);
        if resp.toggled {
            self.sim.set_paused(playing);
            if !self.sim.paused {
                self.view_t = None;
            }
        }
        if let Some(seek) = resp.seek {
            self.sim.set_paused(true);
            self.view_t = Some(seek);
        }
    }

    fn frame(&mut self) {
        let input = poll_input();
        let dt = f64::from(input.dt);
        let screen = Rect::new(0.0, 0.0, input.screen.x, input.screen.y);
        self.ui.begin(input);
        self.sim.step(dt);
        self.drain_events();

        let th = self.theme.clone();
        let (bar, rest) = screen.split_top(th.header_h);
        self.top_bar(bar);
        let (scrub, rest) = rest.split_bottom(th.button_h + 2.0 * th.gap + th.margin);
        let bar_h = scrub.h - th.margin;
        self.timeline(Rect::new(
            scrub.x + th.margin,
            scrub.y,
            scrub.w - 2.0 * th.margin,
            bar_h,
        ));
        let body = rest.inset(th.margin);

        let (main, side) = self.main_split.show(&mut self.ui, "main_split", body);
        let controls_h = self.controls_height();
        if !self.laid_out {
            let avail = side.h - widgets::splitter::HANDLE;
            self.side_split.frac = (avail - controls_h) / avail;
            self.laid_out = true;
        }
        self.side_split.min = (220.0, controls_h);
        let (meters, controls) = self.side_split.show(&mut self.ui, "side_split", side);
        self.meters(meters);
        self.controls(controls);
        if self.view == 0 {
            let (left, right) = self.live_split.show(&mut self.ui, "live_split", main);
            self.signals(left);
            let (top, bottom) = self
                .analysis_split
                .show(&mut self.ui, "analysis_split", right);
            self.phase(top);
            self.spectrum(bottom);
        } else {
            self.events(main);
        }

        if let Some(PickerEvent::Chosen(i)) =
            self.picker.show(&mut self.ui, screen, "Waveform", &WAVES)
        {
            self.sim.channels[self.selected].wave = i;
            self.sim.event(self.selected, EventKind::Waveform, 0.0);
        }
        let lines = [
            "History, events and peak holds are cleared.",
            "Signal settings stay as they are.",
        ];
        if self.dialog.show(
            &mut self.ui,
            screen,
            "Reset capture",
            &lines,
            "Reset",
            "Cancel",
        ) == Some(DialogResult::Confirm)
        {
            self.sim.reset();
            self.view_t = None;
        }

        let c = th.canvas;
        clear_background(MqColor::new(c.r, c.g, c.b, 1.0));
        if let Some(copied) = self.ui.take_copied() {
            set_clipboard(&copied);
        }
        let dl = self.ui.end();
        self.painter.paint(dl);
    }
}

fn conf() -> Conf {
    Conf {
        window_title: "iris dashboard".to_owned(),
        window_width: 1600,
        window_height: 900,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(conf)]
async fn main() {
    let mut app = App::new();
    loop {
        app.frame();
        next_frame().await;
    }
}
