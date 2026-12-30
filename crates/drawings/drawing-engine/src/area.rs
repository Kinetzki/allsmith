use glam::DVec2;

/// An upright rectangle on the paper.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Area {
    pub low: DVec2,
    pub high: DVec2,
}

impl Area {
    pub fn new(low: DVec2, size: DVec2) -> Self {
        Self { low, high: low + size }
    }

    /// The smallest one around all points, or `None` without any.
    pub fn around(points: impl IntoIterator<Item = DVec2>) -> Option<Self> {
        points.into_iter().fold(None, |area: Option<Self>, point| {
            let Self { low, high } = area.unwrap_or(Self { low: point, high: point });
            Some(Self { low: low.min(point), high: high.max(point) })
        })
    }

    /// Larger on every side, or smaller when `by` is below 0.
    pub fn widened(self, by: f64) -> Self {
        Self { low: self.low - by, high: self.high + by }
    }

    /// The part of it that lies in another one.
    pub fn within(self, other: Self) -> Self {
        Self { low: self.low.max(other.low), high: self.high.min(other.high) }
    }

    pub fn centre(&self) -> DVec2 {
        self.low.midpoint(self.high)
    }

    /// 0 for a point inside.
    pub fn distance(&self, point: DVec2) -> f64 {
        (self.low - point).max(point - self.high).max(DVec2::ZERO).length()
    }

    /// Whether the two have more in common than their sides.
    pub fn overlaps(&self, other: &Self) -> bool {
        self.low.cmplt(other.high).all() && other.low.cmplt(self.high).all()
    }

    /// Whether the line between two points runs through it.
    pub fn is_crossed(&self, [from, to]: [DVec2; 2]) -> bool {
        let way = to - from;
        let (mut start, mut end) = (0.0_f64, 1.0_f64);
        for axis in 0..2 {
            let (low, high) = (self.low[axis] - from[axis], self.high[axis] - from[axis]);
            if way[axis] == 0.0 {
                if low >= 0.0 || high <= 0.0 {
                    return false;
                }
                continue;
            }
            let [first, last] = [low / way[axis], high / way[axis]];
            (start, end) = (start.max(first.min(last)), end.min(first.max(last)));
        }
        start < end
    }
}

/// How far a point is from the line between two others.
pub fn distance_to_line(point: DVec2, [from, to]: [DVec2; 2]) -> f64 {
    let way = to - from;
    let share = ((point - from).dot(way) / way.length_squared()).clamp(0.0, 1.0);
    if share.is_nan() { point.distance(from) } else { point.distance(from + way * share) }
}

#[cfg(test)]
mod tests {
    use glam::dvec2;

    use super::*;

    #[test]
    fn a_line_crosses_an_area_only_where_it_runs_inside() {
        let area = Area::new(dvec2(10.0, 20.0), dvec2(30.0, 10.0));
        for (from, to, is_crossed) in [
            ([0.0, 25.0], [50.0, 25.0], true),
            ([25.0, 0.0], [25.0, 50.0], true),
            ([0.0, 0.0], [50.0, 50.0], true),
            ([15.0, 22.0], [16.0, 23.0], true),
            ([0.0, 25.0], [9.0, 25.0], false),
            ([0.0, 20.0], [50.0, 20.0], false),
            ([10.0, 0.0], [10.0, 50.0], false),
            ([0.0, 35.0], [50.0, 30.5], false),
            ([0.0, 0.0], [50.0, 10.0], false),
        ] {
            let ends = [DVec2::from_array(from), DVec2::from_array(to)];
            assert_eq!(area.is_crossed(ends), is_crossed, "{from:?} to {to:?}");
            assert_eq!(area.is_crossed([ends[1], ends[0]]), is_crossed, "{to:?} to {from:?}");
        }
    }

    #[test]
    fn areas_overlap_where_they_have_more_in_common_than_their_sides() {
        let area = Area::new(dvec2(10.0, 20.0), dvec2(30.0, 10.0));
        for (low, size, is_shared) in [
            ([35.0, 25.0], [30.0, 10.0], true),
            ([15.0, 22.0], [2.0, 2.0], true),
            ([0.0, 0.0], [90.0, 90.0], true),
            ([0.0, 24.0], [90.0, 1.0], true),
            ([40.0, 20.0], [30.0, 10.0], false),
            ([10.0, 30.0], [30.0, 10.0], false),
            ([15.0, 40.0], [2.0, 2.0], false),
        ] {
            let other = Area::new(DVec2::from_array(low), DVec2::from_array(size));
            assert_eq!((area.overlaps(&other), other.overlaps(&area)), (is_shared, is_shared), "{other:?}");
        }
    }

    #[test]
    fn distances_count_from_the_nearest_place() {
        let area = Area::new(dvec2(10.0, 20.0), dvec2(30.0, 10.0));
        for (point, distance) in [([12.0, 22.0], 0.0), ([7.0, 25.0], 3.0), ([43.0, 34.0], 5.0)] {
            assert_eq!(area.distance(DVec2::from_array(point)), distance);
        }
        let line = [dvec2(0.0, 0.0), dvec2(10.0, 0.0)];
        for (point, distance) in [([5.0, 2.0], 2.0), ([13.0, 4.0], 5.0), ([-3.0, -4.0], 5.0)] {
            assert_eq!(distance_to_line(DVec2::from_array(point), line), distance);
        }
        assert_eq!(distance_to_line(dvec2(3.0, 4.0), [DVec2::ZERO; 2]), 5.0);
    }
}
