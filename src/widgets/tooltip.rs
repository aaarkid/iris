use crate::geom::{Rect, Vec2};
use crate::ui::Ui;

const PAD: f32 = 12.0;

pub fn place(mouse: Vec2, size: Vec2, screen: Vec2) -> Rect {
    let x = (mouse.x + 18.0).min(screen.x - size.x - 4.0).max(4.0);
    let y = if mouse.y + 28.0 + size.y < screen.y {
        mouse.y + 28.0
    } else {
        mouse.y - size.y - 8.0
    };
    Rect::new(x, y, size.x, size.y)
}

pub fn draw(ui: &mut Ui, text: &str) {
    let size = ui.theme.font_small;
    let w = ui.measure().width(text, size) + 2.0 * PAD;
    let r = place(ui.mouse(), Vec2::new(w, size + 2.0 * PAD), ui.input.screen).snapped();
    let t = &ui.theme;
    let (bg, border, fg) = (t.tip_bg, t.tip_border, t.text);
    ui.dl.fill_rect(r, bg);
    ui.dl.stroke_rect(r, 1.0, border);
    ui.dl.text(
        Vec2::new(r.x + PAD, r.y + PAD + size * 0.75),
        text,
        size,
        fg,
    );
}
