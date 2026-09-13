use std::borrow::Cow;

use crate::geom::{Rect, Vec2};

pub const ELLIPSIS: &str = "..";

pub trait TextMeasure {
    fn width(&self, text: &str, size: f32) -> f32;

    fn line_height(&self, size: f32) -> f32 {
        size
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MonoMeasure {
    pub advance: f32,
}

impl Default for MonoMeasure {
    fn default() -> Self {
        Self { advance: 0.55 }
    }
}

impl TextMeasure for MonoMeasure {
    fn width(&self, text: &str, size: f32) -> f32 {
        text.chars().count() as f32 * size * self.advance
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

// Binary search over char boundaries for the longest prefix that fits with the ellipsis.
pub fn fit_text<'a>(m: &dyn TextMeasure, text: &'a str, size: f32, max_w: f32) -> Cow<'a, str> {
    if m.width(text, size) <= max_w {
        return Cow::Borrowed(text);
    }
    let ell = m.width(ELLIPSIS, size);
    if ell > max_w {
        return Cow::Borrowed("");
    }
    let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    let (mut lo, mut hi) = (0usize, ends.len() - 1);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if m.width(&text[..ends[mid]], size) + ell <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    Cow::Owned(format!("{}{}", text[..ends[lo]].trim_end(), ELLIPSIS))
}

pub fn fit_size(m: &dyn TextMeasure, text: &str, bounds: Vec2, min: f32, max: f32) -> f32 {
    let fits = |s: f32| m.width(text, s) <= bounds.x && m.line_height(s) <= bounds.y;
    let (mut lo, mut hi) = (min.round() as i32, max.round() as i32);
    if !fits(lo as f32) {
        return lo as f32;
    }
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        if fits(mid as f32) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo as f32
}

// Cap height as a fraction of the font size, for vertical centring.
pub const BASELINE: f32 = 0.62;

pub fn place(m: &dyn TextMeasure, text: &str, size: f32, r: Rect, align: Align) -> Vec2 {
    let w = m.width(text, size);
    let x = match align {
        Align::Start => r.x,
        Align::Center => r.x + (r.w - w) * 0.5,
        Align::End => r.right() - w,
    };
    Vec2::new(x.round(), (r.y + (r.h + size * BASELINE) * 0.5).round())
}
