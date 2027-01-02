//! Segment tests for bullets, the rangefinder and line of sight: spheres, boxes,
//! the ground plane and the spec's logical humanoid hitbox. Every test returns
//! the distance from the segment start to the first contact, or `None`.

use glam::DVec3;

/// Head sphere radius and standing height of its centre above the feet (spec "Hitboxes").
pub const HEAD_RADIUS_M: f64 = 0.15;
pub const HEAD_HEIGHT_M: f64 = 1.62;
/// The body box is 0.52 m wide and deep and stops this far below the head centre.
pub const BODY_HALF_WIDTH_M: f64 = 0.26;
pub const BODY_TOP_BELOW_HEAD_M: f64 = 0.12;

/// Axis-aligned box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: DVec3,
    pub max: DVec3,
}

impl Aabb {
    pub fn new(min: DVec3, max: DVec3) -> Self {
        Aabb { min, max }
    }

    pub fn center(&self) -> DVec3 {
        (self.min + self.max) / 2.0
    }

    pub fn size(&self) -> DVec3 {
        self.max - self.min
    }
}

/// First contact of segment `p0`→`p1` with a sphere; 0 if `p0` is inside.
pub fn segment_sphere(p0: DVec3, p1: DVec3, center: DVec3, radius: f64) -> Option<f64> {
    let d = p1 - p0;
    let len = d.length();
    if len < 1e-9 {
        return None;
    }
    let f = p0 - center;
    let c = f.length_squared() - radius * radius;
    if c <= 0.0 {
        return Some(0.0);
    }
    let a = d.length_squared();
    let b = 2.0 * f.dot(d);
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return None;
    }
    let t = (-b - disc.sqrt()) / (2.0 * a);
    (0.0..=1.0).contains(&t).then_some(t * len)
}

/// First contact of segment `p0`→`p1` with a box (slab method); 0 if `p0` is inside.
pub fn segment_aabb(p0: DVec3, p1: DVec3, b: &Aabb) -> Option<f64> {
    let d = p1 - p0;
    let len = d.length();
    if len < 1e-9 {
        return None;
    }
    let (mut t_min, mut t_max) = (0.0f64, 1.0f64);
    for axis in 0..3 {
        let (o, v, lo, hi) = (p0[axis], d[axis], b.min[axis], b.max[axis]);
        if v.abs() < 1e-12 {
            if o < lo || o > hi {
                return None;
            }
            continue;
        }
        let (t1, t2) = ((lo - o) / v, (hi - o) / v);
        t_min = t_min.max(t1.min(t2));
        t_max = t_max.min(t1.max(t2));
        if t_min > t_max {
            return None;
        }
    }
    Some(t_min * len)
}

/// Where segment `p0`→`p1` crosses the horizontal plane at `y` going down.
pub fn segment_ground(p0: DVec3, p1: DVec3, y: f64) -> Option<f64> {
    if p0.y > y && p1.y <= y {
        Some((p0.y - y) / (p0.y - p1.y) * (p1 - p0).length())
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyPart {
    Head,
    Body,
}

/// Head sphere centre for a person standing at `feet`.
pub fn head_center(feet: DVec3) -> DVec3 {
    feet + DVec3::Y * HEAD_HEIGHT_M
}

/// Body box for a person standing at `feet`.
pub fn body_box(feet: DVec3) -> Aabb {
    Aabb::new(
        feet - DVec3::new(BODY_HALF_WIDTH_M, 0.0, BODY_HALF_WIDTH_M),
        feet + DVec3::new(
            BODY_HALF_WIDTH_M,
            HEAD_HEIGHT_M - BODY_TOP_BELOW_HEAD_M,
            BODY_HALF_WIDTH_M,
        ),
    )
}

/// First contact with a humanoid standing at `feet`; the nearer part wins.
pub fn segment_humanoid(p0: DVec3, p1: DVec3, feet: DVec3) -> Option<(f64, BodyPart)> {
    let head = segment_sphere(p0, p1, head_center(feet), HEAD_RADIUS_M).map(|d| (d, BodyPart::Head));
    let body = segment_aabb(p0, p1, &body_box(feet)).map(|d| (d, BodyPart::Body));
    match (head, body) {
        (Some(h), Some(b)) => Some(if b.0 < h.0 { b } else { h }),
        (h, b) => h.or(b),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HitKind<T> {
    Ground,
    /// Index into the static boxes.
    Static(usize),
    Target(T, BodyPart),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit<T> {
    /// Distance from the segment start.
    pub distance: f64,
    pub point: DVec3,
    pub kind: HitKind<T>,
}

/// Nearest contact of segment `p0`→`p1` with the ground plane at `ground_y`,
/// the static boxes and humanoid targets given as (id, feet position).
pub fn trace<T: Copy>(
    p0: DVec3,
    p1: DVec3,
    ground_y: f64,
    statics: &[Aabb],
    targets: impl IntoIterator<Item = (T, DVec3)>,
) -> Option<Hit<T>> {
    let mut best: Option<(f64, HitKind<T>)> = segment_ground(p0, p1, ground_y).map(|d| (d, HitKind::Ground));
    let mut consider = |d: f64, kind: HitKind<T>| {
        if best.is_none_or(|(b, _)| d < b) {
            best = Some((d, kind));
        }
    };
    for (i, b) in statics.iter().enumerate() {
        if let Some(d) = segment_aabb(p0, p1, b) {
            consider(d, HitKind::Static(i));
        }
    }
    for (id, feet) in targets {
        if let Some((d, part)) = segment_humanoid(p0, p1, feet) {
            consider(d, HitKind::Target(id, part));
        }
    }
    let dir = (p1 - p0).normalize_or_zero();
    best.map(|(distance, kind)| Hit {
        distance,
        point: p0 + dir * distance,
        kind,
    })
}

/// True if no static box blocks the line from `from` to `to`, ignoring contacts
/// within `clearance` of `to` (so a point standing on a roof is not hidden by it).
pub fn line_of_sight(from: DVec3, to: DVec3, statics: &[Aabb], clearance: f64) -> bool {
    let len = (to - from).length();
    statics
        .iter()
        .filter_map(|b| segment_aabb(from, to, b))
        .all(|d| d >= len - clearance)
}

#[cfg(test)]
mod tests {
    use super::*;

    const O: DVec3 = DVec3::ZERO;

    fn unit_box_at(z: f64) -> Aabb {
        Aabb::new(DVec3::new(-0.5, -0.5, z - 0.5), DVec3::new(0.5, 0.5, z + 0.5))
    }

    #[test]
    fn segment_meets_sphere_at_its_surface() {
        let c = DVec3::new(0.0, 0.0, -10.0);
        assert!((segment_sphere(O, DVec3::new(0.0, 0.0, -20.0), c, 0.15).unwrap() - 9.85).abs() < 1e-9);
        assert_eq!(
            segment_sphere(O, DVec3::new(0.2, 0.0, -20.0), c + DVec3::X * 0.4, 0.15),
            None
        );
        assert_eq!(
            segment_sphere(O, DVec3::new(0.0, 0.0, -9.0), c, 0.15),
            None,
            "ends short"
        );
        assert_eq!(segment_sphere(c, c + DVec3::X, c, 0.15), Some(0.0), "starts inside");
        assert_eq!(segment_sphere(O, O, O, 1.0), None, "zero length");
    }

    #[test]
    fn segment_meets_box_at_its_face() {
        let b = unit_box_at(-10.0);
        assert!((segment_aabb(O, DVec3::new(0.0, 0.0, -20.0), &b).unwrap() - 9.5).abs() < 1e-9);
        assert_eq!(segment_aabb(O, DVec3::new(0.0, 0.0, -9.0), &b), None, "ends short");
        let beside = DVec3::new(2.0, 0.0, 0.0);
        assert_eq!(
            segment_aabb(beside, beside + DVec3::NEG_Z * 20.0, &b),
            None,
            "parallel outside"
        );
        let c = b.center();
        assert_eq!(segment_aabb(c, c + DVec3::X * 5.0, &b), Some(0.0), "starts inside");
        let diagonal = segment_aabb(DVec3::new(-5.0, 0.0, -5.0), DVec3::new(5.0, 0.0, -15.0), &b).unwrap();
        assert!((diagonal - 4.5 * 2f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn ground_is_hit_only_from_above() {
        let d = segment_ground(DVec3::new(0.0, 1.0, 0.0), DVec3::new(0.0, -1.0, -2.0), 0.0).unwrap();
        assert!((d - 0.5 * 8f64.sqrt()).abs() < 1e-9);
        assert_eq!(segment_ground(DVec3::Y, DVec3::Y * 2.0, 0.0), None);
        assert_eq!(segment_ground(DVec3::NEG_Y, DVec3::Y, 0.0), None);
    }

    #[test]
    fn humanoid_has_spec_hitboxes() {
        let feet = DVec3::new(0.0, 0.0, -50.0);
        let at = |y: f64| segment_humanoid(DVec3::new(0.0, y, 0.0), DVec3::new(0.0, y, -100.0), feet);
        assert_eq!(at(1.62).unwrap().1, BodyPart::Head);
        assert!((at(1.62).unwrap().0 - 49.85).abs() < 1e-9);
        let (d, part) = at(1.45).unwrap();
        assert_eq!(part, BodyPart::Body);
        assert!((d - 49.74).abs() < 1e-9, "the body box face is nearer than the head");
        assert_eq!(at(1.70).unwrap().1, BodyPart::Head, "above the body box");
        assert_eq!(at(1.0).unwrap().1, BodyPart::Body);
        assert_eq!(at(1.80), None, "over the head");
        assert!((body_box(feet).size() - DVec3::new(0.52, 1.5, 0.52)).length() < 1e-9);
        // Shot from above hits the head before the body.
        let from_above = segment_humanoid(DVec3::new(0.0, 10.0, -50.0), DVec3::new(0.0, -1.0, -50.0), feet);
        assert_eq!(from_above.unwrap().1, BodyPart::Head);
    }

    #[test]
    fn trace_returns_the_nearest_contact() {
        let end = DVec3::new(0.0, 1.0, -100.0);
        let start = DVec3::new(0.0, 1.0, 0.0);
        let wall = Aabb::new(DVec3::new(-5.0, 0.0, -31.0), DVec3::new(5.0, 3.0, -30.0));
        let target = DVec3::new(0.0, 0.0, -50.0);
        let hit = trace(start, end, 0.0, &[wall], [(7u32, target)]).unwrap();
        assert_eq!(hit.kind, HitKind::Static(0));
        assert!((hit.point - DVec3::new(0.0, 1.0, -30.0)).length() < 1e-9);
        let hit = trace(start, end, 0.0, &[], [(7u32, target)]).unwrap();
        assert_eq!(hit.kind, HitKind::Target(7, BodyPart::Body));
        let down = trace(DVec3::Y, DVec3::new(0.0, -1.0, -10.0), 0.0, &[], [(7u32, target)]).unwrap();
        assert_eq!(down.kind, HitKind::Ground);
        assert!(down.point.y.abs() < 1e-9);
        assert_eq!(trace(start, end, -10.0, &[], std::iter::empty::<(u32, DVec3)>()), None);
    }

    #[test]
    fn line_of_sight_is_blocked_by_boxes_in_between() {
        let wall = unit_box_at(-10.0);
        let eye = DVec3::ZERO;
        assert!(!line_of_sight(eye, DVec3::new(0.0, 0.0, -20.0), &[wall], 0.5));
        assert!(line_of_sight(eye, DVec3::new(0.0, 5.0, -20.0), &[wall], 0.5));
        // A point just past the far face of the box it stands on is not hidden by that box.
        assert!(line_of_sight(eye, DVec3::new(0.0, 0.0, -10.6), &[wall], 1.5));
    }
}
