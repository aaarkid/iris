use std::f64::consts::TAU;

use iris::backend::{poll_input, MqMeasure, Painter};
use iris::canvas::{draw_grid, paint_layer, Layer, LayerBuilder, ScaleBar};
use iris::geojson::{self, LoadOptions, Tangent};
use iris::layout::{self, PanelFrame, Size};
use iris::widgets::{self, Tone};
use iris::{Camera, Color, Rect, Theme, Ui};
use macroquad::color::Color as MqColor;
use macroquad::window::{clear_background, next_frame, Conf};

struct Scene {
    name: String,
    layers: Vec<Layer>,
    tangent: Option<Tangent>,
    error: Option<String>,
}

// Closed noisy ring; `seed` shifts the harmonics so neighbouring rings differ.
fn blob(c: [f64; 2], r: f64, seed: f64, n: usize) -> Vec<[f64; 2]> {
    (0..n)
        .map(|i| {
            let a = i as f64 / n as f64 * TAU;
            let k = 1.0
                + 0.12 * (3.0 * a + seed).sin()
                + 0.07 * (5.0 * a + 2.1 * seed).sin()
                + 0.04 * (9.0 * a + 0.7 * seed).cos();
            [c[0] + r * k * a.cos(), c[1] + r * k * a.sin()]
        })
        .collect()
}

fn closed(ring: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut pts = ring.to_vec();
    pts.extend(ring.first());
    pts
}

fn procedural() -> Scene {
    let mut terrain = LayerBuilder::new(
        "Terrain",
        Color::rgba(120, 170, 150, 26),
        Color::TRANSPARENT,
    );
    let mut contours = LayerBuilder::new(
        "Contours",
        Color::TRANSPARENT,
        Color::rgba(140, 220, 184, 110),
    );
    let peaks = [
        ("Ridge", [-800.0, 600.0], 900.0, 1.3),
        ("Summit", [900.0, -300.0], 1100.0, 4.2),
        ("Knoll", [300.0, 1500.0], 600.0, 2.7),
    ];
    for (name, c, r, seed) in peaks {
        for k in 0..8 {
            let ring = blob(c, r * (1.0 - k as f64 / 9.0), seed + 0.35 * k as f64, 180);
            terrain.polygon(
                std::slice::from_ref(&ring),
                &format!("{name} {} m", (k + 1) * 25),
            );
            contours.line(&closed(&ring));
        }
    }

    let mut lakes = LayerBuilder::new(
        "Lakes",
        Color::rgba(30, 60, 110, 220),
        Color::rgb(90, 140, 200),
    );
    let north = blob([-1600.0, -900.0], 420.0, 0.8, 120);
    let island = blob([-1650.0, -880.0], 120.0, 3.1, 60);
    lakes.polygon(&[north, island], "Lake North");
    lakes.polygon(&[blob([1900.0, 1300.0], 300.0, 5.5, 100)], "Lake East");

    let mut blocks = LayerBuilder::new("Blocks", Color::rgb(54, 56, 74), Color::rgb(110, 114, 136));
    let mut paths = LayerBuilder::new("Paths", Color::TRANSPARENT, Color::rgb(196, 176, 96));
    let (ox, oy) = (-300.0, -1900.0);
    for row in 0..5 {
        for col in 0..7 {
            let j = (row * 7 + col) as f64;
            let (w, h) = (
                110.0 + 60.0 * (j * 1.7).sin().abs(),
                90.0 + 50.0 * (j * 2.3).cos().abs(),
            );
            let (x, y) = (ox + col as f64 * 200.0, oy + row as f64 * 170.0);
            let rect = vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
            let label = format!("Block {}{}", (b'A' + row as u8) as char, col + 1);
            blocks.polygon(&[rect], &label);
        }
    }
    let ew: Vec<[f64; 2]> = (0..=100)
        .map(|i| {
            let x = -2600.0 + 52.0 * i as f64;
            [
                x,
                250.0 * (x / 700.0).sin() - 150.0 + 80.0 * (x / 230.0).cos(),
            ]
        })
        .collect();
    let ns: Vec<[f64; 2]> = (0..=80)
        .map(|i| {
            let y = -2400.0 + 55.0 * i as f64;
            [300.0 * (y / 900.0).cos() + 150.0, y]
        })
        .collect();
    paths.line(&ew);
    paths.line(&ns);
    paths.line(&closed(&blob([400.0, -1500.0], 950.0, 1.9, 140)));

    Scene {
        name: "Procedural".to_owned(),
        layers: vec![
            terrain.build(),
            contours.build(),
            lakes.build(),
            blocks.build(),
            paths.build(),
        ],
        tangent: None,
        error: None,
    }
}

fn load(path: &str, theme: &Theme) -> Scene {
    let read = std::fs::read_to_string(path).map_err(|e| e.to_string());
    let loaded = read.and_then(|text| {
        geojson::load(&text, theme, &LoadOptions::default()).map_err(|e| e.to_string())
    });
    match loaded {
        Ok(s) => Scene {
            name: path.rsplit('/').next().unwrap_or(path).to_owned(),
            layers: s.layers,
            tangent: Some(s.tangent),
            error: None,
        },
        Err(e) => Scene {
            error: Some(e),
            ..procedural()
        },
    }
}

struct App {
    ui: Ui,
    theme: Theme,
    painter: Painter,
    scene: Scene,
    cam: Camera,
    grid: bool,
    fitted: bool,
}

impl App {
    fn fit(&mut self, view: Rect) {
        let boxes = self.scene.layers.iter().filter_map(Layer::bounds);
        let pts: Vec<[f64; 2]> = boxes
            .flat_map(|(lo, hi)| [lo, hi])
            .map(|p| [f64::from(p[0]), f64::from(p[1])])
            .collect();
        self.cam.fit(view, pts, 0.9, 100.0);
    }

    fn panel(&mut self, r: Rect, title: &str) -> Rect {
        let frame = PanelFrame::new(r, &self.theme, false);
        let (dl, m) = self.ui.split();
        frame.draw(dl, &self.theme, m, title);
        frame.body
    }

    fn map(&mut self, r: Rect) -> Rect {
        let title = format!("Map  {}", self.scene.name);
        let view = self.panel(r, &title);
        if !self.fitted {
            self.fit(view);
            self.fitted = true;
        }
        let input = self.ui.input.clone();
        self.cam.handle(view, &input);

        let th = &self.theme;
        let (dl, m) = self.ui.split();
        dl.push_clip(view);
        dl.fill_rect(view, th.canvas);
        if self.grid {
            draw_grid(dl, &self.cam, view, 120.0, th.grid.with_alpha(0.18));
        }
        for layer in &self.scene.layers {
            paint_layer(dl, &self.cam, view, layer, 1.0);
        }
        ScaleBar::default().draw(dl, th, m, view, self.cam.scale);
        dl.pop_clip();
        view
    }

    fn toggle_rows(&self) -> usize {
        (self.scene.layers.len() + 2) / 2
    }

    fn layers(&mut self, r: Rect, view: Rect) {
        let th = self.theme.clone();
        let body = self.panel(r, "Layers");
        let rows = self.toggle_rows();
        let (top, rest) = body.split_top(rows as f32 * (th.button_h + th.gap) - th.gap);
        let cells = layout::grid(top, 2, rows, th.gap);
        let n = self.scene.layers.len();
        for (i, layer) in self.scene.layers.iter_mut().enumerate() {
            let id = format!("layer{i}");
            let resp = widgets::toggle(
                &mut self.ui,
                id.as_str(),
                cells[i],
                &layer.name,
                &mut layer.visible,
            );
            let tip = format!("{} areas", layer.areas.len());
            self.ui.tip(&resp, &tip);
        }
        widgets::toggle(&mut self.ui, "grid", cells[n], "Grid", &mut self.grid);
        let fit = widgets::button(&mut self.ui, "fit", rest.split_bottom(th.button_h).0, "Fit");
        self.ui.tip(&fit, "Zoom to the whole scene");
        if fit.clicked {
            self.fit(view);
        }
    }

    fn cursor(&mut self, r: Rect, view: Rect) {
        let body = self.panel(r, "Cursor");
        let mouse = self.ui.mouse();
        let over = view.contains(mouse);
        let p = self.cam.to_world(view, mouse);
        let hit = self
            .scene
            .layers
            .iter()
            .rev()
            .filter(|l| l.visible && over)
            .find_map(|l| l.hit(p).map(|a| (l.name.clone(), a.label.clone())));
        let dash = || "-".to_owned();
        let world = if over {
            format!("{:.0}, {:.0} m", p[0], p[1])
        } else {
            dash()
        };
        let geo = match self.scene.tangent.filter(|_| over) {
            Some(t) => {
                let (lon, lat) = t.to_geo(p);
                format!("{lat:.5}, {lon:.5}")
            }
            None => dash(),
        };
        let (layer, feature) = hit.unwrap_or_else(|| (dash(), dash()));
        let scale = format!("{:.2} m/px", 1.0 / self.cam.scale);
        let (source, tone) = match &self.scene.error {
            Some(e) => (e.clone(), Tone::Alarm),
            None => (self.scene.name.clone(), Tone::Dim),
        };
        widgets::kv_rows(
            &mut self.ui,
            body,
            &[
                ("World", &world, Tone::Normal),
                ("Lat/lon", &geo, Tone::Normal),
                ("Layer", &layer, Tone::Ok),
                ("Feature", &feature, Tone::Normal),
                ("Scale", &scale, Tone::Dim),
                ("Source", &source, tone),
            ],
        );
    }

    fn frame(&mut self) {
        let input = poll_input();
        let screen = Rect::new(0.0, 0.0, input.screen.x, input.screen.y);
        self.ui.begin(input);
        let th = self.theme.clone();
        let body = screen.inset(th.margin);
        let cols = layout::row(body, &[Size::Fill(1.0), Size::Px(460.0)], th.margin);
        let view = self.map(cols[0]);
        let n = self.toggle_rows() as f32 + 1.0;
        let layers_h = th.header_h + 2.0 * th.pad + n * (th.button_h + th.gap) + th.gap;
        let right = layout::col(cols[1], &[Size::Px(layers_h), Size::Fill(1.0)], th.margin);
        self.layers(right[0], view);
        self.cursor(right[1], view);

        let c = th.canvas;
        clear_background(MqColor::new(c.r, c.g, c.b, 1.0));
        let dl = self.ui.end();
        self.painter.paint(dl);
    }
}

fn conf() -> Conf {
    Conf {
        window_title: "iris canvas".to_owned(),
        window_width: 1600,
        window_height: 900,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(conf)]
async fn main() {
    let theme = Theme {
        header_h: 64.0,
        ..Theme::DARK
    };
    let scene = match std::env::args().nth(1) {
        Some(path) => load(&path, &theme),
        None => procedural(),
    };
    let mut app = App {
        ui: Ui::new(theme.clone(), MqMeasure),
        theme,
        painter: Painter::new(),
        scene,
        cam: Camera::default(),
        grid: true,
        fitted: false,
    };
    loop {
        app.frame();
        next_frame().await;
    }
}
