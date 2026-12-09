//! Deterministic positional sensitivity audits for local point-to-polygon joins.
mod input;

use geo::{
    BoundingRect, MapCoords,
    coordinate_position::{CoordPos, CoordinatePosition},
};
use input::{Position, Projection};
use rstar::{
    AABB, RTree,
    primitives::{GeomWithData, Line, Rectangle},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const EDGE_TOLERANCE_M: f64 = 1e-8;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Segment {
    zone: usize,
    polygon: usize,
    ring: usize,
    edge: usize,
}

type Edge = GeomWithData<Line<Position>, Segment>;

#[derive(Debug, Serialize, PartialEq)]
pub struct Witness {
    pub zone_id: String,
    pub distance_m: f64,
    pub boundary: Position,
    pub polygon_index: usize,
    pub ring_index: usize,
    pub segment_index: usize,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct PointAudit {
    pub id: String,
    pub position: Position,
    pub radius_m: f64,
    pub inside: Vec<String>,
    pub on_boundary: Vec<String>,
    pub nearest: Witness,
    pub reachable: Vec<Witness>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Report {
    pub schema_version: u32,
    pub point_count: usize,
    pub sensitive_count: usize,
    pub metres_per_degree: Position,
    pub points: Vec<PointAudit>,
}

impl Report {
    /// One nearest-boundary witness per point, including stable points.
    pub fn witness_geojson(&self) -> Value {
        let features = self.points.iter().map(|point| {
            let witness = &point.nearest;
            let geometry = if point.position == witness.boundary {
                json!({"type": "Point", "coordinates": point.position})
            } else {
                json!({"type": "LineString", "coordinates": [point.position,witness.boundary]})
            };
            json!({
                "type": "Feature", "id": point.id, "geometry": geometry,
                "properties": {
                    "point_id": point.id, "zone_id": witness.zone_id, "margin_m": witness.distance_m,
                    "radius_m": point.radius_m, "sensitive": !point.reachable.is_empty(),
                    "inside": point.inside, "on_boundary": point.on_boundary,
                    "polygon_index": witness.polygon_index, "ring_index": witness.ring_index,
                    "segment_index": witness.segment_index
                }
            })
        }).collect::<Vec<_>>();
        json!({"type":"FeatureCollection","features":features})
    }
}

fn evidence(
    edge: &Edge,
    distance_squared: f64,
    point: Position,
    original: Position,
    projection: Projection,
    zone_id: &str,
) -> Witness {
    let distance_m = distance_squared.sqrt();
    let snapped = distance_m <= EDGE_TOLERANCE_M;
    Witness {
        zone_id: zone_id.to_owned(),
        distance_m: if snapped { 0.0 } else { distance_m },
        boundary: if snapped {
            original
        } else {
            projection.to_lon_lat(edge.geom().nearest_point(&point))
        },
        polygon_index: edge.data.polygon,
        ring_index: edge.data.ring,
        segment_index: edge.data.edge,
    }
}

/// Audit local WGS84 GeoJSON layers. A disk touching any zone boundary is sensitive.
pub fn audit(points: &str, zones: &str, default_radius_m: f64) -> Result<Report, String> {
    if !input::valid_radius(default_radius_m) {
        return Err("default radius must be nonnegative and have a finite square".into());
    }
    let input::Inputs {
        points,
        zones,
        projection,
    } = input::read(points, zones)?;
    let zones = zones
        .into_iter()
        .map(|(id, geometry)| {
            (
                id,
                geometry.map_coords(|p| input::coord(projection.to_xy([p.x, p.y]))),
            )
        })
        .collect::<Vec<_>>();

    let mut edges = Vec::new();
    let mut parts = Vec::new();
    for (zone, (_, geometry)) in zones.iter().enumerate() {
        for (polygon, part) in geometry.iter().enumerate() {
            let bbox = part
                .bounding_rect()
                .ok_or("validated polygon has no bounds")?;
            parts.push(GeomWithData::new(
                Rectangle::from_corners([bbox.min().x, bbox.min().y], [bbox.max().x, bbox.max().y]),
                (zone, polygon),
            ));
            for (ring, line) in std::iter::once(part.exterior())
                .chain(part.interiors())
                .enumerate()
            {
                for (edge, segment) in line.lines().enumerate() {
                    if segment.start == segment.end {
                        continue;
                    }
                    edges.push(GeomWithData::new(
                        Line::new(
                            [segment.start.x, segment.start.y],
                            [segment.end.x, segment.end.y],
                        ),
                        Segment {
                            zone,
                            polygon,
                            ring,
                            edge,
                        },
                    ));
                }
            }
        }
    }
    let boundary_index = RTree::bulk_load(edges);
    let polygon_index = RTree::bulk_load(parts);
    let mut result = Vec::with_capacity(points.len());
    let mut sensitive_count = 0;
    for point in points {
        let xy = projection.to_xy(point.position);
        let radius = point.radius.unwrap_or(default_radius_m);
        let mut memberships = BTreeMap::new();
        for part in polygon_index.locate_in_envelope_intersecting(&AABB::from_point(xy)) {
            let (zone, polygon) = part.data;
            match zones[zone].1.0[polygon].coordinate_position(&input::coord(xy)) {
                CoordPos::Inside => {
                    memberships.insert(zone, CoordPos::Inside);
                }
                CoordPos::OnBoundary => {
                    memberships.entry(zone).or_insert(CoordPos::OnBoundary);
                }
                CoordPos::Outside => {}
            }
        }

        let mut candidates = boundary_index.nearest_neighbor_iter_with_distance_2(&xy);
        let first = candidates.next().ok_or("zones have no boundary segments")?;
        let cutoff = (radius + EDGE_TOLERANCE_M).max(first.1.sqrt() + EDGE_TOLERANCE_M);
        let mut closest_by_zone = BTreeMap::<usize, (&Edge, f64)>::new();
        for (edge, squared) in std::iter::once(first)
            .chain(candidates)
            .take_while(|(_, squared)| *squared <= cutoff * cutoff)
        {
            let entry = closest_by_zone
                .entry(edge.data.zone)
                .or_insert((edge, squared));
            if (squared, edge.data) < (entry.1, entry.0.data) {
                *entry = (edge, squared);
            }
            if squared <= EDGE_TOLERANCE_M * EDGE_TOLERANCE_M {
                memberships.insert(edge.data.zone, CoordPos::OnBoundary);
            }
        }
        let (nearest_edge, nearest_distance) = closest_by_zone
            .values()
            .copied()
            .min_by(|(a, da), (b, db)| da.total_cmp(db).then(a.data.cmp(&b.data)))
            .ok_or("zones have no usable boundary segments")?;
        let make_witness = |edge: &Edge, squared| {
            evidence(
                edge,
                squared,
                xy,
                point.position,
                projection,
                &zones[edge.data.zone].0,
            )
        };
        let mut reachable = closest_by_zone
            .into_values()
            .filter(|(_, squared)| squared.sqrt() <= radius + EDGE_TOLERANCE_M)
            .map(|(edge, squared)| make_witness(edge, squared))
            .collect::<Vec<_>>();
        reachable.sort_by(|a, b| {
            a.distance_m
                .total_cmp(&b.distance_m)
                .then(a.zone_id.cmp(&b.zone_id))
        });
        sensitive_count += usize::from(!reachable.is_empty());
        result.push(PointAudit {
            id: point.id,
            position: point.position,
            radius_m: radius,
            inside: memberships
                .iter()
                .filter(|(_, position)| **position == CoordPos::Inside)
                .map(|(&zone, _)| zones[zone].0.clone())
                .collect(),
            on_boundary: memberships
                .into_iter()
                .filter(|(_, position)| *position == CoordPos::OnBoundary)
                .map(|(zone, _)| zones[zone].0.clone())
                .collect(),
            nearest: make_witness(nearest_edge, nearest_distance),
            reachable,
        });
    }

    Ok(Report {
        schema_version: 1,
        point_count: result.len(),
        sensitive_count,
        metres_per_degree: [projection.x_scale, input::METRES_PER_DEGREE],
        points: result,
    })
}

#[cfg(feature = "web")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn audit_browser(points: &str, zones: &str, radius: f64) -> Result<String, String> {
    let report = audit(points, zones, radius)?;
    serde_json::to_string(&json!({"witness_geojson": report.witness_geojson(), "report": report}))
        .map_err(|error| error.to_string())
}
