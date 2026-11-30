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
    Delete,
    // Letter pressed with Ctrl or Alt held, lowercase.
    Char(char),
}

#[derive(Clone, Debug, Default)]
pub struct Input {
    pub screen: Vec2,
    pub mouse: Vec2,
    pub pressed: bool,
    pub down: bool,
    pub released: bool,
    pub right_pressed: bool,
    pub right_down: bool,
    pub right_released: bool,
    pub wheel: f32,
    pub keys: Vec<Key>,
    pub chars: Vec<char>,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub clipboard: Option<String>,
    pub dt: f32,
}

impl Input {
    pub fn key(&self, k: Key) -> bool {
        self.keys.contains(&k)
    }

    pub fn key_char(&self, c: char) -> bool {
        self.key(Key::Char(c.to_ascii_lowercase()))
    }

    pub fn shortcut(&self, c: char) -> bool {
        self.ctrl && self.key_char(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_need_ctrl_and_match_either_case() {
        let mut input = Input {
            keys: vec![Key::Char('v'), Key::Delete],
            ..Input::default()
        };
        assert!(input.key_char('V') && !input.shortcut('v'));
        input.ctrl = true;
        assert!(input.shortcut('v') && !input.shortcut('c') && input.key(Key::Delete));
    }
}
