use glam::{DMat4, DVec3};

/// How far beside a triangle a line still counts as crossing it, as a share of its size. Without this,
/// rounding lets lines slip through the seam between two triangles.
const SEAM: f64 = 1e-9;

/// A line of sight, scaled so that the parameter of a point on it is its view depth.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sight {
    pub origin: DVec3,
    pub direction: DVec3,
    pub near: f64,
    pub far: f64,
}

impl Sight {
    /// The same line in another space. Depths stay the same.
    pub fn transformed(&self, transform: &DMat4) -> Self {
        Self {
            origin: transform.transform_point3(self.origin),
            direction: transform.transform_vector3(self.direction),
            ..*self
        }
    }

    /// The depth at which the line enters the box, if it does.
    pub fn enters(&self, min: DVec3, max: DVec3) -> Option<f64> {
        let (mut enter, mut leave) = (self.near, self.far);
        for axis in 0..3 {
            let (origin, direction) = (self.origin[axis], self.direction[axis]);
            if direction == 0.0 {
                if origin < min[axis] || origin > max[axis] {
                    return None;
                }
                continue;
            }
            let (a, b) = ((min[axis] - origin) / direction, (max[axis] - origin) / direction);
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
        }
        (enter <= leave).then_some(enter)
    }

    /// The depth at which the line crosses the triangle, from either side.
    pub fn crosses(&self, [a, b, c]: [DVec3; 3]) -> Option<f64> {
        let (ab, ac) = (b - a, c - a);
        let p = self.direction.cross(ac);
        let determinant = ab.dot(p);
        if determinant == 0.0 {
            return None;
        }
        let to_origin = self.origin - a;
        let u = to_origin.dot(p) / determinant;
        let q = to_origin.cross(ab);
        let v = self.direction.dot(q) / determinant;
        let depth = ac.dot(q) / determinant;
        let is_inside = u >= -SEAM && v >= -SEAM && u + v <= 1.0 + SEAM;
        (is_inside && (self.near..=self.far).contains(&depth)).then_some(depth)
    }
}

#[cfg(test)]
mod tests {
    use glam::{DQuat, EulerRot};

    use super::*;

    #[test]
    fn a_line_through_the_seam_of_a_square_crosses_one_of_its_triangles() {
        let missed = (0..100_000).filter(|step| {
            let step = f64::from(*step);
            let turn = DQuat::from_euler(EulerRot::XYZ, step * 0.7, step * 0.3, step * 1.1);
            let size = 1.0 + step % 997.0;
            let [a, b, c, d] = [[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0]]
                .map(|corner| (turn * (DVec3::from_array(corner) * size)).as_vec3().as_dvec3());
            let direction = (turn * DVec3::new((step * 0.9).sin(), (step * 1.7).sin(), 1.0)).normalize();
            let origin = a.lerp(c, 0.01 + step % 89.0 / 90.0) - direction * 1000.0;
            let sight = Sight { origin, direction, near: 0.0, far: 2000.0 };
            sight.crosses([a, b, c]).or(sight.crosses([a, c, d])).is_none()
        });
        assert_eq!(missed.count(), 0);
    }
}
