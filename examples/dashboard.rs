use std::f64::consts::TAU;

use iris::backend::{poll_input, MqMeasure, Painter};
use iris::layout::{self, PanelFrame, Size};
use iris::plot::{BucketStore, RangeMode, StripChart};
use iris::text::{self, Align};
use iris::widgets::{self, Grow, Mark, PeakHold, Picker, PickerEvent, Span, Tone};
use iris::{Rect, Theme, Ui};
use macroquad::color::Color as MqColor;
use macroquad::window::{clear_background, next_frame, Conf};

const WAVES: [&str; 8] = [
    "Sine",
    "Square",
    "Triangle",
    "Sawtooth",
    "Chirp",
    "Noise",
    "Pulse train",
    "Damped sine",
];
const WINDOWS: [(&str, f64); 3] = [("10 s", 10.0), ("30 s", 30.0), ("60 s", 60.0)];
const RATE_HZ: f64 = 200.0;
const FULL: f32 = 2.0;
const HISTORY_S: f64 = 60.0;
const SPIKE: f32 = 1.6;

struct Channel {
    name: &'static str,
    wave: usize,
    freq: f64,
    amp: f64,
    phase: f64,
    last: f32,
    glitch: u32,
    spike_t: f64,
    level: PeakHold,
    high: PeakHold,
    low: PeakHold,
}

impl Channel {
    fn new(name: &'static str, wave: usize, freq: f64, amp: f64) -> Self {
        Self {
            name,
            wave,
            freq,
            amp,
            phase: 0.0,
            last: 0.0,
            glitch: 0,
            spike_t: f64::NEG_INFINITY,
            level: PeakHold::new(1.0, 1.5),
            high: PeakHold::new(1.0, 1.5),
            low: PeakHold::new(1.0, 1.5),
        }
    }
}

struct App {
    ui: Ui,
    theme: Theme,
    painter: Painter,
    store: BucketStore,
    charts: Vec<StripChart>,
    channels: Vec<Channel>,
    window: usize,
    selected: usize,
    noise: f64,
    paused: bool,
    view_t: Option<f64>,
    marks: Vec<Mark>,
    picker: Picker,
    t: f64,
    next_sample: f64,
    samples: u64,
    rng: u64,
}

impl App {
    fn new() -> Self {
        let theme = Theme {
            header_h: 64.0,
            ..Theme::DARK
        };
        Self {
            ui: Ui::new(theme.clone(), MqMeasure::default()),
            theme,
            painter: Painter::new(),
            store: BucketStore::new(3, 60.0, 0.02),
            charts: (0..3)
                .map(|_| StripChart::new(10.0, RangeMode::Symmetric, 0.5))
                .collect(),
            channels: vec![
                Channel::new("A", 0, 0.5, 1.0),
                Channel::new("B", 4, 0.2, 0.8),
                Channel::new("C", 6, 1.5, 1.2),
            ],
            window: 0,
            selected: 0,
            noise: 0.05,
            paused: false,
            view_t: None,
            marks: Vec::new(),
            picker: Picker::default(),
            t: 0.0,
            next_sample: 0.0,
            samples: 0,
            rng: 0x2545_f491_4f6c_dd1d,
        }
    }

    // xorshift64, mapped to [-1, 1)
    fn noise(rng: &mut u64) -> f64 {
        *rng ^= *rng << 13;
        *rng ^= *rng >> 7;
        *rng ^= *rng << 17;
        (*rng >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }

    fn wave(kind: usize, phase: f64, t: f64, rng: &mut u64) -> f64 {
        let cycle = (phase / TAU).fract();
        match kind {
            0 => phase.sin(),
            1 => phase.sin().signum(),
            2 => 4.0 * (cycle - (cycle + 0.5).floor()).abs() - 1.0,
            3 => 2.0 * cycle - 1.0,
            4 => (phase + 4.0 * (0.15 * t).sin()).sin(),
            5 => Self::noise(rng),
            6 => f64::from(u8::from(cycle < 0.1)),
            _ => phase.sin() * (-3.0 * (t / 4.0).fract()).exp(),
        }
    }

    fn step(&mut self, dt: f64) {
        if self.paused {
            return;
        }
        let end = self.t + dt.min(0.25);
        while self.next_sample <= end {
            let t = self.next_sample;
            let mut values = [0.0f32; 3];
            for (i, (ch, v)) in self.channels.iter_mut().zip(&mut values).enumerate() {
                ch.phase = (ch.phase + TAU * ch.freq / RATE_HZ).rem_euclid(TAU);
                let clean = ch.amp * Self::wave(ch.wave, ch.phase, t, &mut self.rng);
                // About one glitch per channel every 8 s, 25 ms long.
                if ch.glitch == 0 && Self::noise(&mut self.rng) > 1.0 - 2.0 / (8.0 * RATE_HZ) {
                    ch.glitch = 5;
                }
                let noisy = clean + self.noise * Self::noise(&mut self.rng);
                *v = if ch.glitch > 0 {
                    0.9 * FULL * if clean < 0.0 { -1.0 } else { 1.0 }
                } else {
                    noisy as f32
                };
                ch.glitch = ch.glitch.saturating_sub(1);
                if v.abs() >= SPIKE && t - ch.spike_t > 0.5 {
                    let color = self.theme.series_color(i);
                    self.marks.push(Mark {
                        t,
                        color,
                        span: Span::Above,
                    });
                }
                if v.abs() >= SPIKE {
                    ch.spike_t = t;
                }
                ch.last = *v;
            }
            self.store.push(t, &values);
            self.samples += 1;
            self.next_sample += 1.0 / RATE_HZ;
        }
        self.t = end;
        let oldest = self.t - HISTORY_S;
        self.marks.retain(|m| m.t >= oldest);
        for ch in &mut self.channels {
            ch.level.update(ch.last.abs(), dt as f32);
            ch.high.update(ch.last, dt as f32);
            ch.low.update(-ch.last, dt as f32);
        }
    }

    fn reset(&mut self) {
        self.store.clear();
        self.marks.clear();
        self.view_t = None;
        for ch in &mut self.channels {
            ch.level = PeakHold::new(1.0, 1.5);
            ch.high = PeakHold::new(1.0, 1.5);
            ch.low = PeakHold::new(1.0, 1.5);
        }
    }

    fn label(&mut self, r: Rect, s: &str, align: Align) {
        let size = self.theme.font_small;
        let (dl, m) = self.ui.split();
        let s = text::fit_text(m, s, size, r.w).into_owned();
        let at = text::place(m, &s, size, r, align);
        dl.text(at, &s, size, self.theme.text_dim);
    }

    fn panel(&mut self, r: Rect, title: &str) -> Rect {
        let frame = PanelFrame::new(r, &self.theme, false);
        let (dl, m) = self.ui.split();
        frame.draw(dl, &self.theme, m, title);
        frame.body
    }

    fn top_bar(&mut self, r: Rect) {
        let th = self.theme.clone();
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

        let bar = r.inset_xy(th.pad, ((r.h - th.button_h) * 0.5).floor());
        let w = |s: &str| layout::button_width(m, &th, s);
        let widths = [w("Reset"), 3.0 * w("60 s")];
        let cells = layout::row_from_right(bar, &widths, th.gap);
        let labels: Vec<&str> = WINDOWS.iter().map(|w| w.0).collect();
        if widgets::segmented(&mut self.ui, "window", cells[1], &labels, &mut self.window) {
            for c in &mut self.charts {
                c.window = WINDOWS[self.window].1;
            }
        }
        let reset = widgets::button(&mut self.ui, "reset", cells[0], "Reset");
        self.ui.tip(&reset, "Clear history and peaks");
        if reset.clicked {
            self.reset();
        }
    }

    fn signals(&mut self, r: Rect) {
        let body = self.panel(r, "Signals");
        let now = self.shown_t();
        let rows = layout::col(body, &[Size::Fill(1.0); 3], self.theme.gap * 2.0);
        for (i, row) in rows.into_iter().enumerate() {
            let (head, plot) = row.split_top(self.theme.font_small + self.theme.gap);
            let ch = &self.channels[i];
            let head_text = format!("{}  {}  {:.2} Hz", ch.name, WAVES[ch.wave], ch.freq);
            self.label(head, &head_text, Align::Start);
            let color = self.theme.series_color(i);
            let (dl, m) = self.ui.split();
            self.charts[i].draw(dl, &self.theme, m, plot, &self.store, &[(i, color)], now);
        }
    }

    fn meters(&mut self, r: Rect, title: &str, bipolar: bool) {
        let th = self.theme.clone();
        let body = self.panel(r, title);
        let (names, bars) = body.split_bottom(th.font_small + th.gap);
        let cols = layout::row(bars, &[Size::Fill(1.0); 3], th.gap * 3.0);
        let name_cols = layout::row(names, &[Size::Fill(1.0); 3], th.gap * 3.0);
        for (i, ch) in self.channels.iter().enumerate() {
            let (dl, _) = self.ui.split();
            if bipolar {
                let peaks = (-ch.low.value, ch.high.value);
                widgets::bipolar_meter(dl, &th, cols[i], ch.last, Some(peaks), FULL, Grow::Up);
            } else {
                let peak = Some(ch.level.value);
                widgets::bar_meter(dl, &th, cols[i], ch.last.abs(), peak, FULL, Grow::Up);
            }
        }
        for (i, cell) in name_cols.iter().enumerate() {
            self.label(*cell, self.channels[i].name, Align::Center);
        }
    }

    fn slider_row(
        &mut self,
        r: Rect,
        id: &str,
        name: &str,
        value: f64,
        range: (f64, f64),
        step: f64,
    ) -> f64 {
        let cells = layout::row(
            r,
            &[Size::Frac(0.3), Size::Fill(1.0), Size::Px(90.0)],
            self.theme.gap,
        );
        self.label(cells[0], name, Align::Start);
        let mut v = value;
        widgets::slider(&mut self.ui, id, cells[1], &mut v, range.0..=range.1, step);
        self.label(cells[2], &format!("{v:.2}"), Align::End);
        v
    }

    fn controls(&mut self, r: Rect) {
        let th = self.theme.clone();
        let body = self.panel(r, "Channel");
        let h = th.button_h;
        let rows = layout::col(body, &[Size::Px(h); 5], th.gap);
        let names: Vec<&str> = self.channels.iter().map(|c| c.name).collect();
        widgets::segmented(&mut self.ui, "channel", rows[0], &names, &mut self.selected);
        let sel = self.selected;
        let wave_label = format!("Waveform: {}", WAVES[self.channels[sel].wave]);
        let pick = widgets::button(&mut self.ui, "wave", rows[1], &wave_label);
        self.ui.tip(&pick, "Choose a waveform");
        if pick.clicked {
            self.picker.open();
        }
        let ch = &self.channels[sel];
        let (freq, amp) = (ch.freq, ch.amp);
        self.channels[sel].freq =
            self.slider_row(rows[2], "freq", "Frequency", freq, (0.05, 5.0), 0.05);
        self.channels[sel].amp =
            self.slider_row(rows[3], "amp", "Amplitude", amp, (0.0, 1.5), 0.05);
        self.noise = self.slider_row(rows[4], "noise", "Noise", self.noise, (0.0, 0.5), 0.01);
    }

    fn readout(&mut self, r: Rect) {
        let body = self.panel(r, "Readout");
        let ch = &self.channels[self.selected];
        let value = format!("{:+.3}", ch.last);
        let peak = format!("{:.3}", ch.level.value);
        let tone = if ch.level.value >= 0.8 * FULL {
            Tone::Warn
        } else {
            Tone::Normal
        };
        let range = format!("{:+.2} .. {:+.2}", -ch.low.value, ch.high.value);
        let samples = self.samples.to_string();
        let time = format!("{:.1} s", self.shown_t());
        let state = if self.paused {
            ("Paused", Tone::Warn)
        } else {
            ("Running", Tone::Ok)
        };
        widgets::kv_rows(
            &mut self.ui,
            body,
            &[
                ("Time", &time, Tone::Normal),
                ("State", state.0, state.1),
                ("Value", &value, Tone::Normal),
                ("Peak", &peak, tone),
                ("Range", &range, Tone::Dim),
                ("Samples", &samples, Tone::Normal),
            ],
        );
    }

    fn shown_t(&self) -> f64 {
        self.view_t.unwrap_or(self.t)
    }

    fn timeline(&mut self, r: Rect) {
        let range = ((self.t - HISTORY_S).max(0.0), self.t.max(1.0));
        let (playing, t) = (!self.paused, self.shown_t());
        let resp = widgets::scrubber(&mut self.ui, "scrub", r, playing, t, range, &self.marks);
        if resp.toggled {
            self.paused = !self.paused;
            let span = if self.paused { Span::Below } else { Span::Tall };
            let color = self.theme.text_dim;
            self.marks.push(Mark {
                t: self.t,
                color,
                span,
            });
            if !self.paused {
                self.view_t = None;
            }
        }
        if let Some(seek) = resp.seek {
            self.paused = true;
            self.view_t = Some(seek);
        }
    }

    fn frame(&mut self) {
        let input = poll_input();
        let dt = f64::from(input.dt);
        let screen = Rect::new(0.0, 0.0, input.screen.x, input.screen.y);
        self.ui.begin(input);
        self.step(dt);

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
        let sizes = [Size::Frac(0.48), Size::Frac(0.2), Size::Fill(1.0)];
        let cols = layout::row(body, &sizes, th.margin);
        self.signals(cols[0]);
        let mid = layout::col(cols[1], &[Size::Fill(1.0); 2], th.margin);
        self.meters(mid[0], "Level", false);
        self.meters(mid[1], "Signed", true);
        let controls_h = th.header_h + 2.0 * th.pad + 5.0 * th.button_h + 4.0 * th.gap;
        let right = layout::col(cols[2], &[Size::Px(controls_h), Size::Fill(1.0)], th.margin);
        self.controls(right[0]);
        self.readout(right[1]);

        if let Some(PickerEvent::Chosen(i)) =
            self.picker.show(&mut self.ui, screen, "Waveform", &WAVES)
        {
            self.channels[self.selected].wave = i;
            let color = self.theme.series_color(self.selected);
            self.marks.push(Mark {
                t: self.t,
                color,
                span: Span::Across,
            });
        }

        let c = th.canvas;
        clear_background(MqColor::new(c.r, c.g, c.b, 1.0));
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
