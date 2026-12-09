# iris

Immediate-mode 2D UI, real-time plotting, and a pan/zoom vector canvas in Rust. Layout, input routing, clipping, and plot decimation emit into a retained `DrawList` without requiring a window or GPU context, paired with an optional `macroquad` mesh batcher.

![Dashboard example](assets/dashboard.png)

![Vector canvas example](assets/canvas.png)

## Features

- `default` — pure `std` core: `Rect`/`Vec2`, dark theme tokens, pixel-snapped `DrawList`, polygon/segment clipping, row/column layout and draggable `Splitter` panes, `ScrollArea`, widgets (buttons, checkboxes, tabs, dropdowns, context menus, sliders, drag values, cursor `TextInput`, collapsing sections, sortable multi-column `Table`, leveled `LogView`, modal `Dialog`, callouts, filterable modal `Picker`, docked `SideTree` drawer, timeline `Scrubber`, peak-hold unipolar/bipolar meters), and plotting (`StripChart`, `XyPlot` with hover crosshair, `Heatmap`, inline `sparkline`).
- `macroquad` — `Painter` mesh batcher (`=0.4.16`, `default-features = false`), built-in or custom `.ttf` font measurement, and frame input polling.
- `canvas` — 2D world `Camera` grid, configurable scale bar, ring simplification, banded point-in-polygon hit-testing, and tiled `lyon_tessellation` polygon/polyline chunks.
- `geojson` — local tangent-plane projection and GeoJSON `FeatureCollection` loader on top of `canvas`.

## Examples

```sh
cargo run --example dashboard --features macroquad
cargo run --example canvas --all-features
cargo run --example canvas --all-features -- path/to/map.geojson
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
