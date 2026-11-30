use macroquad::color::Color as MqColor;
use macroquad::input::{
    get_char_pressed, is_key_down, is_key_pressed, is_mouse_button_down, is_mouse_button_pressed,
    is_mouse_button_released, mouse_position, mouse_wheel, KeyCode, MouseButton,
};
use macroquad::models::{draw_mesh, Mesh, Vertex};
use std::cell::RefCell;

use macroquad::miniquad::window::{clipboard_get, clipboard_set};
use macroquad::text::{draw_text_ex, load_ttf_font_from_bytes, measure_text, Font, TextParams};
use macroquad::time::get_frame_time;
use macroquad::window::{screen_height, screen_width};

use crate::color::Color;
use crate::draw::{Cmd, DrawList};
use crate::geom::Vec2;
use crate::input::{Input, Key};
use crate::text::TextMeasure;

// macroquad clamps a draw call at 5000 indices.
const MAX_INDICES: usize = 4990;

const REPEAT_DELAY: f32 = 0.45;
const REPEAT_EVERY: f32 = 0.04;

const REPEATS: [Key; 6] = [
    Key::Backspace,
    Key::Delete,
    Key::Left,
    Key::Right,
    Key::Up,
    Key::Down,
];

const KEYS: [(KeyCode, Key); 12] = [
    (KeyCode::Tab, Key::Tab),
    (KeyCode::Enter, Key::Enter),
    (KeyCode::Space, Key::Space),
    (KeyCode::Escape, Key::Escape),
    (KeyCode::Up, Key::Up),
    (KeyCode::Down, Key::Down),
    (KeyCode::Left, Key::Left),
    (KeyCode::Right, Key::Right),
    (KeyCode::Home, Key::Home),
    (KeyCode::End, Key::End),
    (KeyCode::Backspace, Key::Backspace),
    (KeyCode::Delete, Key::Delete),
];

const LETTERS: [KeyCode; 26] = [
    KeyCode::A,
    KeyCode::B,
    KeyCode::C,
    KeyCode::D,
    KeyCode::E,
    KeyCode::F,
    KeyCode::G,
    KeyCode::H,
    KeyCode::I,
    KeyCode::J,
    KeyCode::K,
    KeyCode::L,
    KeyCode::M,
    KeyCode::N,
    KeyCode::O,
    KeyCode::P,
    KeyCode::Q,
    KeyCode::R,
    KeyCode::S,
    KeyCode::T,
    KeyCode::U,
    KeyCode::V,
    KeyCode::W,
    KeyCode::X,
    KeyCode::Y,
    KeyCode::Z,
];

thread_local! {
    // Seconds each KEYS entry has been held, for editing-key auto-repeat.
    static HELD: RefCell<[f32; 12]> = const { RefCell::new([0.0; 12]) };
}

fn mq_color(c: Color) -> MqColor {
    MqColor::new(c.r, c.g, c.b, c.a)
}

pub struct Painter {
    mesh: Mesh,
    font: Option<Font>,
}

impl Default for Painter {
    fn default() -> Self {
        Self::new()
    }
}

impl Painter {
    pub fn new() -> Self {
        Self {
            mesh: Mesh {
                vertices: Vec::with_capacity(MAX_INDICES),
                indices: Vec::with_capacity(MAX_INDICES),
                texture: None,
            },
            font: None,
        }
    }

    pub fn with_font(mut self, font: Font) -> Self {
        self.font = Some(font);
        self
    }

    pub fn paint(&mut self, dl: &DrawList) {
        for cmd in dl.cmds() {
            match cmd {
                Cmd::Rect { rect, color } => {
                    let (a, b) = (rect.min(), rect.max());
                    let quad = [a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)];
                    self.quad(quad, *color);
                }
                Cmd::Line { a, b, width, color } => {
                    let d = *b - *a;
                    let len = d.length();
                    if len > 0.0 {
                        let n = d.perp() * (width * 0.5 / len);
                        self.quad([*a + n, *b + n, *b - n, *a - n], *color);
                    }
                }
                Cmd::Tri { a, b, c, color } => self.tri([*a, *b, *c], *color),
                Cmd::Text {
                    pos,
                    text,
                    size,
                    color,
                } => {
                    self.flush();
                    let params = TextParams {
                        font: self.font.as_ref(),
                        font_size: size.round() as u16,
                        color: mq_color(*color),
                        ..Default::default()
                    };
                    draw_text_ex(text, pos.x, pos.y, params);
                }
            }
        }
        self.flush();
    }

    fn push(&mut self, pts: &[Vec2], color: Color, idx: &[u16]) {
        if self.mesh.indices.len() + idx.len() > MAX_INDICES {
            self.flush();
        }
        let base = self.mesh.vertices.len() as u16;
        let c = mq_color(color);
        self.mesh
            .vertices
            .extend(pts.iter().map(|p| Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, c)));
        self.mesh.indices.extend(idx.iter().map(|i| base + i));
    }

    fn quad(&mut self, p: [Vec2; 4], color: Color) {
        self.push(&p, color, &[0, 1, 2, 0, 2, 3]);
    }

    fn tri(&mut self, p: [Vec2; 3], color: Color) {
        self.push(&p, color, &[0, 1, 2]);
    }

    pub fn flush(&mut self) {
        if !self.mesh.indices.is_empty() {
            draw_mesh(&self.mesh);
            self.mesh.vertices.clear();
            self.mesh.indices.clear();
        }
    }
}

#[derive(Clone, Default)]
pub struct MqMeasure {
    font: Option<Font>,
}

impl MqMeasure {
    pub fn with_font(font: Font) -> Self {
        Self { font: Some(font) }
    }
}

impl TextMeasure for MqMeasure {
    fn width(&self, text: &str, size: f32) -> f32 {
        measure_text(text, self.font.as_ref(), size.round() as u16, 1.0).width
    }
}

pub fn load_ttf_bytes(bytes: &[u8]) -> Result<Font, macroquad::Error> {
    load_ttf_font_from_bytes(bytes)
}

pub fn set_clipboard(text: &str) {
    clipboard_set(text);
}

// Pressed this frame, or an editing key held past the delay and due for a repeat.
fn repeated(dt: f32) -> Vec<Key> {
    HELD.with_borrow_mut(|held| {
        KEYS.iter()
            .zip(held.iter_mut())
            .filter_map(|((code, key), t)| {
                // A tap can press and release within one frame.
                if !is_key_down(*code) {
                    *t = 0.0;
                    return is_key_pressed(*code).then_some(*key);
                }
                let before = *t;
                *t += dt;
                let step = |s: f32| ((s - REPEAT_DELAY) / REPEAT_EVERY).floor();
                let repeat = REPEATS.contains(key) && *t > REPEAT_DELAY && step(*t) > step(before);
                (is_key_pressed(*code) || repeat).then_some(*key)
            })
            .collect()
    })
}

pub fn poll_input() -> Input {
    let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
    let alt = is_key_down(KeyCode::LeftAlt) || is_key_down(KeyCode::RightAlt);
    let mut chars = Vec::new();
    while let Some(c) = get_char_pressed() {
        if !c.is_control() && !ctrl && !alt {
            chars.push(c);
        }
    }
    let dt = get_frame_time();
    let mut keys = repeated(dt);
    if ctrl || alt {
        let letters = LETTERS.iter().zip('a'..='z');
        keys.extend(
            letters
                .filter(|(k, _)| is_key_pressed(**k))
                .map(|(_, c)| Key::Char(c)),
        );
    }
    let clipboard = (ctrl && is_key_pressed(KeyCode::V))
        .then(clipboard_get)
        .flatten();
    let (mx, my) = mouse_position();
    let wheel = mouse_wheel().1;
    Input {
        screen: Vec2::new(screen_width(), screen_height()),
        mouse: Vec2::new(mx, my),
        pressed: is_mouse_button_pressed(MouseButton::Left),
        down: is_mouse_button_down(MouseButton::Left),
        released: is_mouse_button_released(MouseButton::Left),
        right_pressed: is_mouse_button_pressed(MouseButton::Right),
        right_down: is_mouse_button_down(MouseButton::Right),
        right_released: is_mouse_button_released(MouseButton::Right),
        wheel: if wheel == 0.0 { 0.0 } else { wheel.signum() },
        keys,
        chars,
        shift: is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift),
        ctrl,
        alt,
        clipboard,
        dt,
    }
}
