use geo::{Coord, LineString, MultiPolygon, Polygon, Validation};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub type Position = [f64; 2];
pub const METRES_PER_DEGREE: f64 = 111_195.080_233_532_9;

pub struct Point {
    pub id: String,
    pub position: Position,
    pub radius: Option<f64>,
}

#[derive(Clone, Copy)]
pub struct Projection {
    origin: Position,
    pub x_scale: f64,
}

impl Projection {
    pub fn to_xy(self, [lon, lat]: Position) -> Position {
        [
            (lon - self.origin[0]) * self.x_scale,
            (lat - self.origin[1]) * METRES_PER_DEGREE,
        ]
    }

    pub fn to_lon_lat(self, [x, y]: Position) -> Position {
        [
            self.origin[0] + x / self.x_scale,
            self.origin[1] + y / METRES_PER_DEGREE,
        ]
    }
}

#[derive(Deserialize)]
struct Collection {
    #[serde(rename = "type")]
    kind: String,
    features: Vec<Feature>,
}

#[derive(Deserialize)]
struct Feature {
    #[serde(rename = "type")]
    kind: String,
    id: Option<Value>,
    properties: Option<BTreeMap<String, Value>>,
    geometry: Geometry,
}

#[derive(Deserialize)]
#[serde(tag = "type", content = "coordinates")]
enum Geometry {
    Point(Vec<f64>),
    Polygon(Vec<Vec<Vec<f64>>>),
    MultiPolygon(Vec<Vec<Vec<Vec<f64>>>>),
}

fn features(input: &str, layer: &str) -> Result<Vec<(String, Feature)>, String> {
    let collection: Collection =
        serde_json::from_str(input).map_err(|error| format!("{layer}: {error}"))?;
    if collection.kind != "FeatureCollection" {
        return Err(format!("{layer}: expected a GeoJSON FeatureCollection"));
    }
    let mut ids = BTreeSet::new();
    collection
        .features
        .into_iter()
        .enumerate()
        .map(|(index, feature)| {
            let id = match feature
                .id
                .as_ref()
                .or_else(|| feature.properties.as_ref()?.get("id"))
            {
                Some(Value::String(id)) if !id.trim().is_empty() => id.clone(),
                Some(Value::Number(id)) if id.is_i64() || id.is_u64() => id.to_string(),
                _ => {
                    return Err(format!(
                        "{layer} feature {index}: expected a nonempty id or properties.id"
                    ));
                }
            };
            if feature.kind != "Feature" || !ids.insert(id.clone()) {
                return Err(format!(
                    "{layer} feature {id}: invalid Feature type or duplicate ID"
                ));
            }
            Ok((id, feature))
        })
        .collect()
}

fn position(values: &[f64]) -> Result<Position, String> {
    match values {
        [lon, lat] | [lon, lat, _]
            if (-180.0..=180.0).contains(lon) && (-80.0..=80.0).contains(lat) =>
        {
            Ok([*lon, *lat])
        }
        _ => Err("expected [longitude, latitude, optional altitude], with |latitude| ≤ 80°".into()),
    }
}

fn polygon(rings: Vec<Vec<Vec<f64>>>, frame: &mut Bounds) -> Result<Polygon<f64>, String> {
    let mut rings = rings.into_iter().map(|ring| {
        let positions = ring
            .iter()
            .map(|values| position(values))
            .collect::<Result<Vec<_>, _>>()?;
        if positions.len() < 4 || positions.first() != positions.last() {
            return Err("each ring must be closed and have at least four positions".to_string());
        }
        for &position in &positions {
            frame.add(position);
        }
        Ok(LineString::from(positions))
    });
    let shell = rings.next().ok_or("polygon has no exterior ring")??;
    Ok(Polygon::new(shell, rings.collect::<Result<_, _>>()?))
}

struct Bounds {
    min: Position,
    max: Position,
}

impl Bounds {
    fn new() -> Self {
        Self {
            min: [f64::INFINITY; 2],
            max: [f64::NEG_INFINITY; 2],
        }
    }

    fn add(&mut self, position: Position) {
        for (i, value) in position.into_iter().enumerate() {
            self.min[i] = self.min[i].min(value);
            self.max[i] = self.max[i].max(value);
        }
    }

    fn projection(self) -> Result<Projection, String> {
        if (0..2).any(|i| self.max[i] - self.min[i] > 2.0) {
            return Err(
                "combined extent must be ≤ 2° per axis and may not span the antimeridian".into(),
            );
        }
        let origin = [
            (self.min[0] + self.max[0]) / 2.0,
            (self.min[1] + self.max[1]) / 2.0,
        ];
        Ok(Projection {
            origin,
            x_scale: METRES_PER_DEGREE * origin[1].to_radians().cos(),
        })
    }
}

pub struct Inputs {
    pub points: Vec<Point>,
    pub zones: Vec<(String, MultiPolygon<f64>)>,
    pub projection: Projection,
}

pub fn read(points: &str, zones: &str) -> Result<Inputs, String> {
    let mut frame = Bounds::new();
    let mut point_layer = Vec::new();
    for (id, feature) in features(points, "points")? {
        let Geometry::Point(raw) = feature.geometry else {
            return Err(format!("point {id}: expected Point geometry"));
        };
        let position = position(&raw).map_err(|error| format!("point {id}: {error}"))?;
        frame.add(position);
        let radius = feature
            .properties
            .as_ref()
            .and_then(|props| props.get("radius_m"));
        let radius = match radius {
            None | Some(Value::Null) => None,
            Some(value) => Some(value.as_f64().filter(|v| valid_radius(*v)).ok_or_else(|| {
                format!("point {id}: radius_m must be a nonnegative finite number")
            })?),
        };
        point_layer.push(Point {
            id,
            position,
            radius,
        });
    }

    let mut zone_layer = Vec::new();
    for (id, feature) in features(zones, "zones")? {
        let parts = match feature.geometry {
            Geometry::Polygon(rings) => vec![rings],
            Geometry::MultiPolygon(parts) if !parts.is_empty() => parts,
            _ => {
                return Err(format!(
                    "zone {id}: expected nonempty Polygon or MultiPolygon geometry"
                ));
            }
        };
        let shapes = parts
            .into_iter()
            .map(|rings| polygon(rings, &mut frame))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("zone {id}: {error}"))?;
        let geometry = MultiPolygon::new(shapes);
        zone_layer.push((id, geometry));
    }
    if zone_layer.is_empty() {
        return Err("zones: expected at least one feature".into());
    }
    let projection = frame.projection()?;
    for (id, geometry) in &zone_layer {
        geometry
            .check_validation()
            .map_err(|error| format!("zone {id}: {error}"))?;
    }
    zone_layer.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    Ok(Inputs {
        points: point_layer,
        zones: zone_layer,
        projection,
    })
}

pub fn valid_radius(radius: f64) -> bool {
    radius.is_finite() && radius >= 0.0 && radius <= f64::MAX.sqrt()
}

pub fn coord([x, y]: Position) -> Coord {
    Coord { x, y }
}
