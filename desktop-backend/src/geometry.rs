use crate::MapPoint;
use serde::{Deserialize, Serialize};

const EPSILON: f64 = 1e-10;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    fn difference(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
        }
    }

    fn scaled(self, scale: f64) -> Self {
        Self {
            x: self.x * scale,
            y: self.y * scale,
        }
    }

    fn cross(self, other: Self) -> f64 {
        self.x * other.y - self.y * other.x
    }

    fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

pub type Quad = [Point; 4];

struct Projection {
    origin: Point,
    scale: f64,
    a: f64,
    b: f64,
    d: f64,
    e: f64,
    g: f64,
    h: f64,
}

impl Projection {
    // Maps the ordered unit-square corners to a convex quadrilateral.
    fn new(corners: Quad) -> Option<Self> {
        let origin = corners[0];
        let relative = corners.map(|point| point.difference(origin));
        let scale = relative.iter().fold(0.0_f64, |scale, point| {
            scale.max(point.x.abs()).max(point.y.abs())
        });
        if !scale.is_finite() || scale <= 0.0 || !corners.iter().all(|point| point.is_finite()) {
            return None;
        }
        let points = relative.map(|point| point.scaled(1.0 / scale));
        let edges: [Point; 4] = std::array::from_fn(|i| points[(i + 1) % 4].difference(points[i]));
        let winding = edges[0].cross(edges[1]).signum();
        if (0..4).any(|i| edges[i].cross(edges[(i + 1) % 4]) * winding <= EPSILON) {
            return None;
        }

        let [p0, p1, p2, p3] = points;
        let first = p1.difference(p2);
        let second = p3.difference(p2);
        let delta = p0.difference(p1).difference(p3.difference(p2));
        let determinant = first.cross(second);
        let g = delta.cross(second) / determinant;
        let h = first.cross(delta) / determinant;
        Some(Self {
            origin,
            scale,
            a: (1.0 + g) * p1.x,
            b: (1.0 + h) * p3.x,
            d: (1.0 + g) * p1.y,
            e: (1.0 + h) * p3.y,
            g,
            h,
        })
    }

    fn to_unit(&self, input: Point) -> Option<Point> {
        let point = input.difference(self.origin).scaled(1.0 / self.scale);
        let u = Point {
            x: self.a - point.x * self.g,
            y: self.d - point.y * self.g,
        };
        let v = Point {
            x: self.b - point.x * self.h,
            y: self.e - point.y * self.h,
        };
        let determinant = u.cross(v);
        if !determinant.is_finite() || determinant.abs() <= EPSILON {
            return None;
        }
        let x = point.cross(v) / determinant;
        let y = u.cross(point) / determinant;
        let bounds = -EPSILON..=1.0 + EPSILON;
        if !bounds.contains(&x) || !bounds.contains(&y) {
            return None;
        }
        Some(Point {
            x: x.clamp(0.0, 1.0),
            y: y.clamp(0.0, 1.0),
        })
    }

    fn to_quad(&self, point: Point) -> Option<Point> {
        let w = 1.0 + self.g * point.x + self.h * point.y;
        if w.abs() <= EPSILON {
            return None;
        }
        let point = Point {
            x: self.origin.x + self.scale * (self.a * point.x + self.b * point.y) / w,
            y: self.origin.y + self.scale * (self.d * point.x + self.e * point.y) / w,
        };
        point.is_finite().then_some(point)
    }
}

/// Convert a minimap click to shared coordinates. Corners are map NW, NE, SE, SW.
pub fn minimap_to_map(position: Point, minimap: Quad) -> Option<MapPoint> {
    let point = Projection::new(minimap)?.to_unit(position)?;
    Some(MapPoint {
        x: point.x,
        y: point.y,
    })
}

/// Project a shared coordinate onto the local minimap, including rotated layouts.
pub fn map_to_minimap(point: MapPoint, minimap: Quad) -> Option<Point> {
    if !point.is_valid() {
        return None;
    }
    Projection::new(minimap)?.to_quad(Point {
        x: point.x,
        y: point.y,
    })
}

/// The viewport uses screen TL, TR, BR, BL. Each footprint corner is the
/// corresponding point on the minimap, in the same local pixels as `minimap`.
pub fn viewport_to_map(
    position: Point,
    viewport: Quad,
    footprint: Quad,
    minimap: Quad,
) -> Option<MapPoint> {
    let unit = Projection::new(viewport)?.to_unit(position)?;
    let pixel = Projection::new(footprint)?.to_quad(unit)?;
    minimap_to_map(pixel, minimap)
}
