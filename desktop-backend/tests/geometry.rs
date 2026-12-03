use dow4_desktop_backend::{
    geometry::{map_to_minimap, minimap_to_map, viewport_to_map, Point, Quad},
    MapPoint,
};

const fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

const SQUARE: Quad = [p(0.0, 0.0), p(100.0, 0.0), p(100.0, 100.0), p(0.0, 100.0)];
const DIAMOND: Quad = [
    p(100.0, 0.0),
    p(200.0, 100.0),
    p(100.0, 200.0),
    p(0.0, 100.0),
];

#[test]
fn perspective_projection_then_teammate_minimap_projection() {
    let footprint = [p(20.0, 20.0), p(80.0, 20.0), p(100.0, 80.0), p(0.0, 80.0)];
    let point = viewport_to_map(p(50.0, 50.0), SQUARE, footprint, SQUARE).unwrap();
    assert!((point.x - 0.5).abs() < 1e-9);
    assert!((point.y - 0.425).abs() < 1e-9);

    let teammate = map_to_minimap(point, DIAMOND).unwrap();
    assert!((teammate.x - 107.5).abs() < 1e-9);
    assert!((teammate.y - 92.5).abs() < 1e-9);
    let round_trip = minimap_to_map(teammate, DIAMOND).unwrap();
    assert!((round_trip.x - point.x).abs() < 1e-9);
    assert!((round_trip.y - point.y).abs() < 1e-9);
}

#[test]
fn rejects_ambiguous_calibration_and_off_map_clicks() {
    assert!(minimap_to_map(p(1.0, 1.0), DIAMOND).is_none());
    assert!(minimap_to_map(p(f64::NAN, 0.0), SQUARE).is_none());
    let crossed = [SQUARE[0], SQUARE[2], SQUARE[1], SQUARE[3]];
    assert!(viewport_to_map(p(50.0, 50.0), SQUARE, crossed, SQUARE).is_none());
    assert!(map_to_minimap(MapPoint { x: 1.01, y: 0.5 }, DIAMOND).is_none());
    assert_eq!(
        minimap_to_map(DIAMOND[0], DIAMOND),
        Some(MapPoint { x: 0.0, y: 0.0 })
    );
}
