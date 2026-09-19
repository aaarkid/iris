use crate::geom::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Tab,
    Enter,
    Space,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Backspace,
}

#[derive(Clone, Debug, Default)]
pub struct Input {
    pub screen: Vec2,
    pub mouse: Vec2,
    pub pressed: bool,
    pub down: bool,
    pub released: bool,
    pub wheel: f32,
    pub keys: Vec<Key>,
    pub chars: Vec<char>,
    pub shift: bool,
    pub dt: f32,
}

impl Input {
    pub fn key(&self, k: Key) -> bool {
        self.keys.contains(&k)
    }
}
