use std::collections::VecDeque;
use std::f64::consts::TAU;

use iris::plot::{BucketStore, Heatmap};
use iris::widgets::PeakHold;

pub const WAVES: [&str; 8] = [
    "Sine",
    "Square",
    "Triangle",
    "Sawtooth",
    "Chirp",
    "Noise",
    "Pulse train",
    "Damped sine",
];
pub const RATE_HZ: f64 = 200.0;
pub const FULL: f32 = 2.0;
pub const HISTORY_S: f64 = 60.0;
const SPIKE: f32 = 1.6;
const RAW: usize = 1600;
const BINS: usize = 48;
const COLUMN_S: f64 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Spike,
    Waveform,
    Pause,
    Resume,
}

impl EventKind {
    pub fn label(self) -> &'static str {
        match self {
            EventKind::Spike => "spike",
            EventKind::Waveform => "waveform",
            EventKind::Pause => "pause",
            EventKind::Resume => "resume",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub t: f64,
    pub channel: usize,
    pub kind: EventKind,
    pub value: f32,
}

pub struct Channel {
    pub name: &'static str,
    pub wave: usize,
    pub freq: f64,
    pub amp: f64,
    phase: f64,
    pub last: f32,
    glitch: u32,
    spike_t: f64,
    pub level: PeakHold,
    pub high: PeakHold,
    pub low: PeakHold,
    pub raw: VecDeque<f32>,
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
            raw: VecDeque::with_capacity(RAW),
        }
    }
}

pub struct Sim {
    pub channels: Vec<Channel>,
    pub store: BucketStore,
    pub heat: Heatmap,
    pub heat_channel: usize,
    pub events: Vec<Event>,
    pub fresh: Vec<Event>,
    pub noise: f64,
    pub glitches: bool,
    pub paused: bool,
    pub t: f64,
    pub samples: u64,
    next_sample: f64,
    next_column: f64,
    rng: u64,
}

impl Sim {
    pub fn new() -> Self {
        Self {
            channels: vec![
                Channel::new("A", 0, 0.5, 1.0),
                Channel::new("B", 4, 0.35, 0.8),
                Channel::new("C", 6, 1.5, 1.2),
            ],
            store: BucketStore::new(3, HISTORY_S, 0.02),
            heat: Self::fresh_heat(),
            heat_channel: 2,
            events: Vec::new(),
            fresh: Vec::new(),
            noise: 0.05,
            glitches: true,
            paused: false,
            t: 0.0,
            samples: 0,
            next_sample: 0.0,
            next_column: 0.0,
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

    pub fn event(&mut self, channel: usize, kind: EventKind, value: f32) {
        let e = Event {
            t: self.t,
            channel,
            kind,
            value,
        };
        self.events.push(e);
        self.fresh.push(e);
    }

    pub fn set_paused(&mut self, paused: bool) {
        if paused != self.paused {
            self.paused = paused;
            let kind = if paused {
                EventKind::Pause
            } else {
                EventKind::Resume
            };
            self.event(0, kind, 0.0);
        }
    }

    pub fn step(&mut self, dt: f64) {
        if self.paused {
            return;
        }
        let end = self.t + dt.min(0.25);
        while self.next_sample <= end {
            let t = self.next_sample;
            let mut values = [0.0f32; 3];
            let mut spikes = Vec::new();
            for (i, (ch, v)) in self.channels.iter_mut().zip(&mut values).enumerate() {
                ch.phase = (ch.phase + TAU * ch.freq / RATE_HZ).rem_euclid(TAU);
                let clean = ch.amp * Self::wave(ch.wave, ch.phase, t, &mut self.rng);
                // About one glitch per channel every 8 s, 25 ms long.
                let roll = Self::noise(&mut self.rng) > 1.0 - 2.0 / (8.0 * RATE_HZ);
                if self.glitches && ch.glitch == 0 && roll {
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
                    spikes.push((i, *v));
                }
                if v.abs() >= SPIKE {
                    ch.spike_t = t;
                }
                ch.last = *v;
                if ch.raw.len() == RAW {
                    ch.raw.pop_front();
                }
                ch.raw.push_back(*v);
            }
            self.store.push(t, &values);
            self.samples += 1;
            self.next_sample += 1.0 / RATE_HZ;
            self.t = t;
            for (i, v) in spikes {
                self.event(i, EventKind::Spike, v);
            }
        }
        self.t = end;
        while self.next_column <= self.t {
            let col = self.spectrum();
            self.heat.push_column(&col);
            self.next_column += COLUMN_S;
        }
        self.events.retain(|e| e.t >= end - HISTORY_S);
        for ch in &mut self.channels {
            ch.level.update(ch.last.abs(), dt as f32);
            ch.high.update(ch.last, dt as f32);
            ch.low.update(-ch.last, dt as f32);
        }
    }

    // Hann-windowed DFT of the last 8 s with the mean removed; bin k is k / 8 Hz, in dB.
    fn spectrum(&self) -> Vec<f32> {
        let raw = &self.channels[self.heat_channel].raw;
        let n = raw.len().max(1) as f64;
        let mean = raw.iter().map(|v| f64::from(*v)).sum::<f64>() / n;
        (0..BINS)
            .map(|k| {
                let (mut re, mut im) = (0.0, 0.0);
                for (i, v) in raw.iter().enumerate() {
                    let w = 0.5 - 0.5 * (TAU * i as f64 / n).cos();
                    let a = TAU * k as f64 * i as f64 / RAW as f64;
                    re += (f64::from(*v) - mean) * w * a.cos();
                    im -= (f64::from(*v) - mean) * w * a.sin();
                }
                (20.0 * (re.hypot(im) / n * 4.0 + 1e-4).log10()) as f32
            })
            .collect()
    }

    fn fresh_heat() -> Heatmap {
        let mut h = Heatmap::new(120, BINS);
        h.range = Some((-42.0, 0.0));
        h
    }

    pub fn reset(&mut self) {
        self.store.clear();
        self.events.clear();
        self.heat = Self::fresh_heat();
        for ch in &mut self.channels {
            ch.level = PeakHold::new(1.0, 1.5);
            ch.high = PeakHold::new(1.0, 1.5);
            ch.low = PeakHold::new(1.0, 1.5);
            ch.raw.clear();
        }
    }

    pub fn recent(&self, ch: usize, n: usize) -> Vec<f32> {
        let raw = &self.channels[ch].raw;
        raw.iter()
            .skip(raw.len().saturating_sub(n))
            .copied()
            .collect()
    }
}
