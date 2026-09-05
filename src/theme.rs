use crate::color::Color;

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub canvas: Color,
    pub panel: Color,
    pub surface: Color,
    pub overlay: Color,
    pub raised: Color,
    pub hover: Color,
    pub active: Color,
    pub row_hover: Color,
    pub line: Color,
    pub grid: Color,
    pub text: Color,
    pub text_dim: Color,
    pub scrim: Color,
    pub tip_bg: Color,
    pub tip_border: Color,
    pub accent: Color,
    pub ok: Color,
    pub warn: Color,
    pub alarm: Color,
    pub series: [Color; 6],

    pub font: f32,
    pub font_small: f32,
    pub font_title: f32,
    pub margin: f32,
    pub gap: f32,
    pub pad: f32,
    pub button_h: f32,
    pub button_pad_x: f32,
    pub header_h: f32,
    pub row_h: f32,
    pub hairline: f32,
    pub tip_delay: f32,
}

impl Theme {
    pub const DARK: Theme = Theme {
        canvas: Color::rgb(9, 11, 26),
        panel: Color::rgb(22, 22, 30),
        surface: Color::rgb(19, 20, 27),
        overlay: Color::rgba(16, 16, 22, 240),
        raised: Color::rgb(36, 37, 48),
        hover: Color::rgb(54, 56, 74),
        active: Color::rgb(41, 92, 77),
        row_hover: Color::rgb(60, 60, 80),
        line: Color::rgb(89, 92, 112),
        grid: Color::rgba(89, 92, 112, 127),
        text: Color::rgb(255, 255, 255),
        text_dim: Color::rgb(173, 173, 189),
        scrim: Color::rgba(10, 10, 14, 170),
        tip_bg: Color::rgba(10, 10, 14, 245),
        tip_border: Color::rgb(150, 165, 158),
        accent: Color::rgb(140, 220, 184),
        ok: Color::rgb(120, 170, 150),
        warn: Color::rgb(255, 170, 90),
        alarm: Color::rgb(230, 80, 80),
        series: [
            Color::rgb(255, 170, 90),
            Color::rgb(140, 220, 184),
            Color::rgb(132, 138, 160),
            Color::rgb(120, 170, 230),
            Color::rgb(196, 176, 96),
            Color::rgb(200, 140, 220),
        ],

        font: 28.0,
        font_small: 24.0,
        font_title: 40.0,
        margin: 12.0,
        gap: 8.0,
        pad: 18.0,
        button_h: 52.0,
        button_pad_x: 14.0,
        header_h: 84.0,
        row_h: 40.0,
        hairline: 1.0,
        tip_delay: 0.35,
    };

    pub fn series_color(&self, i: usize) -> Color {
        self.series[i % self.series.len()]
    }
}

impl Default for Theme {
    fn default() -> Self {
        Theme::DARK
    }
}
