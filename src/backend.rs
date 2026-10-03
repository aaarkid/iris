use macroquad::color::Color as MqColor;
use macroquad::input::{
    get_char_pressed, is_key_down, is_key_pressed, is_mouse_button_down, is_mouse_button_pressed,
    is_mouse_button_released, mouse_position, mouse_wheel, KeyCode, MouseButton,
};
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::text::{draw_text_ex, measure_text, TextParams};
use macroquad::time::get_frame_time;
use macroquad::window::{screen_height, screen_width};

use crate::color::Color;
use crate::draw::{Cmd, DrawList};
use crate::geom::Vec2;
use crate::input::{Input, Key};
use crate::text::TextMeasure;

// macroquad clamps a draw call at 5000 indices.
const MAX_INDICES: usize = 4990;

const KEYS: [(KeyCode, Key); 11] = [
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
];

fn mq_color(c: Color) -> MqColor {
    MqColor::new(c.r, c.g, c.b, c.a)
}

pub struct Painter {
    mesh: Mesh,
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
        }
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

#[derive(Clone, Copy, Debug, Default)]
pub struct MqMeasure;

impl TextMeasure for MqMeasure {
    fn width(&self, text: &str, size: f32) -> f32 {
        measure_text(text, None, size.round() as u16, 1.0).width
    }
}

pub fn poll_input() -> Input {
    let mut chars = Vec::new();
    while let Some(c) = get_char_pressed() {
        if !c.is_control() {
            chars.push(c);
        }
    }
    let (mx, my) = mouse_position();
    let wheel = mouse_wheel().1;
    Input {
        screen: Vec2::new(screen_width(), screen_height()),
        mouse: Vec2::new(mx, my),
        pressed: is_mouse_button_pressed(MouseButton::Left),
        down: is_mouse_button_down(MouseButton::Left),
        released: is_mouse_button_released(MouseButton::Left),
        wheel: if wheel == 0.0 { 0.0 } else { wheel.signum() },
        keys: KEYS
            .iter()
            .filter(|(k, _)| is_key_pressed(*k))
            .map(|(_, key)| *key)
            .collect(),
        chars,
        shift: is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift),
        dt: get_frame_time(),
    }
}
