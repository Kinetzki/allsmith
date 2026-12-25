/// How close together points may lie, in CSS pixels.
const LEAST_DISTANCE: f64 = 8.0;

/// Millimetres, far more than any page or board needs.
const LARGEST_STEP: f64 = 1e6;

/// A grid whose points are a step apart, starting at the origin.
#[derive(Clone, Copy)]
pub(crate) struct Grid {
    /// Millimetres.
    step: f64,
}

impl Grid {
    /// Nothing for a step that makes no sense.
    pub fn new(step: f64) -> Option<Self> {
        (step > 0.0 && step <= LARGEST_STEP).then_some(Self { step })
    }

    /// The distance between the points that are drawn, in millimetres. It is the step, or 2, 5, 10, 20 and so on times
    /// as long, whatever is the first that does not fill a picture with pixels of this size.
    pub fn visible_step(&self, pixel: f64) -> f64 {
        let mut step = self.step;
        loop {
            for multiple in [step, 2.0 * step, 5.0 * step] {
                if multiple >= LEAST_DISTANCE * pixel {
                    return multiple;
                }
            }
            step *= 10.0;
        }
    }
}
