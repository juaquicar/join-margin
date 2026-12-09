use join_margin::audit;
use serde_json::{Value, json};

fn ring(w: f64, s: f64, e: f64, n: f64) -> Value {
    json!([[w, s], [e, s], [e, n], [w, n], [w, s]])
}

fn feature(id: &str, kind: &str, coordinates: Value) -> Value {
    json!({"type":"Feature","id":id,"geometry":{"type":kind,"coordinates":coordinates},"properties":{}})
}

fn collection(features: Vec<Value>) -> String {
    json!({"type":"FeatureCollection","features":features}).to_string()
}

#[test]
fn finds_a_submetre_overlap_without_sampling() {
    let a = feature("A", "Polygon", json!([ring(0., 0., 0.001, 0.001)]));
    let b = feature("B", "Polygon", json!([ring(0.000999, 0., 0.002, 0.001)]));
    let p = feature("cabinet", "Point", json!([0.000998, 0.0005]));
    let report = audit(&collection(vec![p]), &collection(vec![a, b]), 0.2).unwrap();
    let row = &report.points[0];
    assert_eq!(row.inside, ["A"]);
    assert_eq!(row.nearest.zone_id, "B");
    assert!((row.nearest.distance_m - 0.111195).abs() < 0.00001);
    assert_eq!(row.reachable.len(), 1);
    assert!((row.nearest.boundary[0] - 0.000999).abs() < 1e-12);
}

#[test]
fn preserves_holes_shared_edges_and_multipolygons() {
    let a = feature(
        "A",
        "Polygon",
        json!([
            ring(0., 0., 0.002, 0.002),
            ring(0.0008, 0.0008, 0.0012, 0.0012)
        ]),
    );
    let b = feature(
        "B",
        "MultiPolygon",
        json!([
            [ring(0.002, 0., 0.003, 0.002)],
            [ring(0.004, 0., 0.005, 0.002)]
        ]),
    );
    let points = collection(vec![
        feature("hole", "Point", json!([0.001, 0.001])),
        feature("seam", "Point", json!([0.002, 0.001])),
        feature("island", "Point", json!([0.0045, 0.001])),
    ]);
    let report = audit(&points, &collection(vec![b, a]), 0.).unwrap();
    assert!(report.points[0].inside.is_empty());
    assert_eq!(report.points[0].nearest.ring_index, 1);
    assert_eq!(report.points[1].on_boundary, ["A", "B"]);
    assert_eq!(report.points[1].reachable.len(), 2);
    assert_eq!(report.points[2].inside, ["B"]);
    assert_eq!(report.points[2].nearest.polygon_index, 1);
    assert_eq!(
        report.witness_geojson()["features"][1]["geometry"]["type"],
        "Point"
    );
}

#[test]
fn rejects_invalid_polygon_and_wide_extent() {
    let points = collection(vec![feature("x", "Point", json!([0., 0.]))]);
    let invalid = feature(
        "bow",
        "Polygon",
        json!([[[0., 0.], [0.001, 0.001], [0., 0.001], [0.001, 0.], [0., 0.]]]),
    );
    assert!(
        audit(&points, &collection(vec![invalid]), 0.)
            .unwrap_err()
            .contains("bow")
    );
    let wide = feature("wide", "Polygon", json!([ring(0., 0., 20., 1.)]));
    assert!(
        audit(&points, &collection(vec![wide]), 0.)
            .unwrap_err()
            .contains("extent")
    );
}

#[test]
fn keeps_distinct_overlapping_memberships_and_stable_ties() {
    let geometry = json!([ring(0., 0., 0.001, 0.001)]);
    let a = feature("A", "Polygon", geometry.clone());
    let z = feature("Z", "Polygon", geometry);
    let points = collection(vec![feature("x", "Point", json!([0.0001, 0.0005]))]);
    let report = audit(&points, &collection(vec![z.clone(), a.clone()]), 20.).unwrap();
    assert_eq!(report.points[0].inside, ["A", "Z"]);
    assert_eq!(report.points[0].nearest.zone_id, "A");
    assert_eq!(report.points[0].reachable.len(), 2);
    assert_eq!(
        report,
        audit(&points, &collection(vec![a, z]), 20.).unwrap()
    );
}
