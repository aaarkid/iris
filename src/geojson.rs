use std::fmt;

use serde_json::Value;

use crate::canvas::layer::{Layer, LayerBuilder};
use crate::theme::Theme;

const EARTH_RADIUS_M: f64 = 6_371_008.8;

// Equirectangular plane touching the globe at the origin; error stays at centimetres over ~10 km.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tangent {
    pub lon0: f64,
    pub lat0: f64,
}

impl Tangent {
    pub fn to_local(self, lon: f64, lat: f64) -> [f64; 2] {
        let k = self.lat0.to_radians().cos() * EARTH_RADIUS_M;
        [
            (lon - self.lon0).to_radians() * k,
            (lat - self.lat0).to_radians() * EARTH_RADIUS_M,
        ]
    }

    pub fn to_geo(self, p: [f64; 2]) -> (f64, f64) {
        let k = self.lat0.to_radians().cos() * EARTH_RADIUS_M;
        (
            self.lon0 + (p[0] / k).to_degrees(),
            self.lat0 + (p[1] / EARTH_RADIUS_M).to_degrees(),
        )
    }
}

#[derive(Debug)]
pub enum GeoError {
    Json(serde_json::Error),
    NoFeatures,
    NoCoordinates,
}

impl fmt::Display for GeoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GeoError::Json(e) => write!(f, "invalid json: {e}"),
            GeoError::NoFeatures => write!(f, "no features array"),
            GeoError::NoCoordinates => write!(f, "no coordinates"),
        }
    }
}

impl std::error::Error for GeoError {}

#[derive(Clone, Debug)]
pub struct LoadOptions {
    pub group_by: String,
    pub label_key: String,
    pub tile_size: f64,
    pub simplify: f64,
}

impl Default for LoadOptions {
    fn default() -> Self {
        Self {
            group_by: "kind".to_owned(),
            label_key: "name".to_owned(),
            tile_size: 500.0,
            simplify: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GeoScene {
    pub tangent: Tangent,
    pub layers: Vec<Layer>,
    pub skipped: usize,
}

fn lon_lat(v: &Value) -> Option<(f64, f64)> {
    let a = v.as_array()?;
    Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?))
}

fn points(t: Tangent, coords: &Value) -> Vec<[f64; 2]> {
    let list = coords.as_array().map(Vec::as_slice).unwrap_or_default();
    list.iter()
        .filter_map(lon_lat)
        .map(|(lon, lat)| t.to_local(lon, lat))
        .collect()
}

// Middle of the lon/lat box around every coordinate.
fn centre(features: &[Value]) -> Option<(f64, f64)> {
    fn walk(v: &Value, lo: &mut (f64, f64), hi: &mut (f64, f64)) {
        if let Some((lon, lat)) = lon_lat(v) {
            *lo = (lo.0.min(lon), lo.1.min(lat));
            *hi = (hi.0.max(lon), hi.1.max(lat));
        } else if let Some(list) = v.as_array() {
            list.iter().for_each(|c| walk(c, lo, hi));
        }
    }
    let mut lo = (f64::INFINITY, f64::INFINITY);
    let mut hi = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for f in features {
        walk(&f["geometry"]["coordinates"], &mut lo, &mut hi);
    }
    lo.0.is_finite()
        .then_some(((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0))
}

fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

// Features are grouped into one layer per value of `group_by`, else per geometry family.
pub fn load(text: &str, theme: &Theme, opts: &LoadOptions) -> Result<GeoScene, GeoError> {
    let root: Value = serde_json::from_str(text).map_err(GeoError::Json)?;
    let features = root["features"].as_array().ok_or(GeoError::NoFeatures)?;
    let (lon0, lat0) = lon_lat(&root["origin"])
        .or_else(|| centre(features))
        .ok_or(GeoError::NoCoordinates)?;
    let tangent = Tangent { lon0, lat0 };

    let mut groups: Vec<(String, LayerBuilder)> = Vec::new();
    let mut skipped = 0;
    for (i, f) in features.iter().enumerate() {
        let geom = &f["geometry"];
        let coords = &geom["coordinates"];
        let (polygons, lines): (Vec<&Value>, Vec<&Value>) = match geom["type"].as_str() {
            Some("Polygon") => (vec![coords], Vec::new()),
            Some("MultiPolygon") => (
                coords.as_array().into_iter().flatten().collect(),
                Vec::new(),
            ),
            Some("LineString") => (Vec::new(), vec![coords]),
            Some("MultiLineString") => (
                Vec::new(),
                coords.as_array().into_iter().flatten().collect(),
            ),
            _ => {
                skipped += 1;
                continue;
            }
        };
        let family = if polygons.is_empty() {
            "lines"
        } else {
            "areas"
        };
        let group = text_of(&f["properties"][&opts.group_by]).unwrap_or_else(|| family.to_owned());
        let label =
            text_of(&f["properties"][&opts.label_key]).unwrap_or_else(|| format!("{group} {i}"));
        let at = match groups.iter().position(|(g, _)| *g == group) {
            Some(at) => at,
            None => {
                let c = theme.series_color(groups.len());
                let b = LayerBuilder::new(&group, c.with_alpha(0.3), c)
                    .tile_size(opts.tile_size)
                    .simplify(opts.simplify);
                groups.push((group, b));
                groups.len() - 1
            }
        };
        let b = &mut groups[at].1;
        for poly in polygons {
            let rings: Vec<Vec<[f64; 2]>> = poly
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| points(tangent, r))
                .collect();
            b.polygon(&rings, &label);
        }
        for line in lines {
            b.line(&points(tangent, line));
        }
    }
    Ok(GeoScene {
        tangent,
        layers: groups.into_iter().map(|(_, b)| b.build()).collect(),
        skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"{
      "type": "FeatureCollection",
      "origin": [0.0, 45.0],
      "features": [
        {"type": "Feature", "properties": {"kind": "water", "name": "Pond"},
         "geometry": {"type": "Polygon", "coordinates": [
           [[0.0, 45.0], [0.001, 45.0], [0.001, 45.001], [0.0, 45.001], [0.0, 45.0]],
           [[0.0004, 45.0004], [0.0006, 45.0004], [0.0006, 45.0006], [0.0004, 45.0006], [0.0004, 45.0004]]
         ]}},
        {"type": "Feature", "properties": {"kind": "path"},
         "geometry": {"type": "MultiLineString", "coordinates": [[[0.0, 45.0], [0.0, 45.002]], [[0.0, 45.0], [0.002, 45.0]]]}},
        {"type": "Feature", "properties": {},
         "geometry": {"type": "Point", "coordinates": [0.0, 45.0]}}
      ]
    }"#;

    #[test]
    fn tangent_metres_and_fixture_layers() {
        let t = Tangent {
            lon0: 0.0,
            lat0: 45.0,
        };
        // 0.001 deg is 111.195 m of latitude and 78.627 m of longitude at 45 N
        let [e, n] = t.to_local(0.001, 45.001);
        assert!((n - 111.195).abs() < 0.01 && (e - 78.627).abs() < 0.01);
        let (lon, lat) = t.to_geo([e, n]);
        assert!((lon - 0.001).abs() < 1e-12 && (lat - 45.001).abs() < 1e-12);

        let s = load(FIXTURE, &Theme::DARK, &LoadOptions::default()).unwrap();
        let names: Vec<&str> = s.layers.iter().map(|l| l.name.as_str()).collect();
        assert_eq!((names, s.skipped), (vec!["water", "path"], 1));
        let water = &s.layers[0];
        assert_eq!(
            water.hit([10.0, 10.0]).map(|a| a.label.as_str()),
            Some("Pond")
        );
        assert!(water.hit(t.to_local(0.0005, 45.0005)).is_none());
        assert_eq!(s.layers[1].strokes.len(), 2);
        assert!(matches!(
            load("nope", &Theme::DARK, &LoadOptions::default()),
            Err(GeoError::Json(_))
        ));
        assert!(matches!(
            load(r#"{"features": []}"#, &Theme::DARK, &LoadOptions::default()),
            Err(GeoError::NoCoordinates)
        ));
    }
}
