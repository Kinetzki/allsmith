//! Runs `kcl-ezpz` on one cluster.

use std::collections::BTreeSet;

use allsmith_doc_model::EntityId;
use kcl_ezpz::{Config, ConstraintRequest};

use crate::{
    clusters::Cluster,
    conflict::step_by_step,
    drawn::{Drawn, Shape, distance},
    equations::Unknowns,
    frame::{Frame, WORKING_SIZE},
    rules::{Rule, SourcedRule},
    violation::{Measured, Tolerance},
};

/// How far to shake the drawn points before each attempt, in working units. The first attempt
/// starts from the drawing. The next one gets out of positions where the solver is stuck, such
/// as a triangle drawn flat.
pub(crate) const SHAKES: [f64; 2] = [0.0, 1.0];
/// The last resort. These may move the geometry far from where it was drawn.
const HARD_SHAKES: [f64; 2] = [30.0, 200.0];
/// Points closer than this give the solver no direction to move in. Working units.
const TOGETHER: f64 = 1e-3;
/// Solved positions are rounded to a billionth of a millimetre, or they would change a little
/// with every solve and the steps after the sketch would be built again for nothing.
const STEPS_PER_MM: f64 = 1e9;

/// Unknowns up to which the library is asked what can still move. It decomposes a dense matrix
/// for that, which takes a third of a second for so many and ten times as long for twice as many.
const MAX_ANALYSED: usize = 1000;

const MAX_ITERATIONS: usize = 60;
/// Working units, or radians. Some solutions are only crept up to, such as a point at the very
/// edge of a circle. `SETTLED` accepts those and `EXACT` then refines the others.
const SETTLED: f64 = 5e-7;
const EXACT: f64 = 1e-10;

pub(crate) struct SolvedCluster {
    pub shape: Shape,
    pub movable: Vec<EntityId>,
}

/// Fails with rules that contradict each other.
pub(crate) fn solve(drawn: &Drawn, cluster: &Cluster, placed: &[EntityId]) -> Result<SolvedCluster, Vec<SourcedRule>> {
    if cluster.rules.is_empty() {
        let movable = cluster.points.iter().chain(&cluster.radii).copied().collect();
        return Ok(SolvedCluster { shape: Shape::default(), movable });
    }
    let problem = Problem::new(drawn, cluster);
    let shape = problem.solve(placed)?;
    let movable = problem.movable(&shape);
    Ok(SolvedCluster { shape, movable })
}

pub(crate) struct Problem<'a> {
    drawn: &'a Drawn,
    cluster: &'a Cluster,
    frame: Frame,
    tolerance: Tolerance,
    unknowns: Unknowns,
}

impl<'a> Problem<'a> {
    fn new(drawn: &'a Drawn, cluster: &'a Cluster) -> Self {
        let frame = Frame::around(&drawn.shape, cluster);
        Self {
            drawn,
            cluster,
            frame,
            tolerance: Tolerance {
                distance: frame.length_back(1e-6).max(1e-6),
                // The library ignores lines below 1e-4 units, so those are never truly solved.
                collapsed: frame.length_back(2e-4),
            },
            unknowns: Unknowns::of(cluster),
        }
    }

    /// A drawing that obeys the rules is returned as it is. Everything else moves as little as
    /// needed, and `placed` points and radii only if they cannot stay.
    fn solve(&self, placed: &[EntityId]) -> Result<Shape, Vec<SourcedRule>> {
        let rules = &self.cluster.rules;
        let drawn = self.drawn_part();
        let on_edges = self.drawn.reread(drawn.clone());
        // When an edge has moved, the rules can hold on the wrong side of it by chance.
        if self.obeys(rules, &drawn) && self.obeys(rules, &on_edges) {
            return Ok(on_edges);
        }
        let pins = self.unknowns.pins(&self.to_working_units(&drawn), placed);
        let all_pins = pins.concat();
        let miss = |shape: &Shape| self.moved(shape, placed);
        let solve = |from: &Shape, sides: &Shape, pins: &[ConstraintRequest]| self.approach(rules, from, sides, pins);
        let accept = |solved: Option<Shape>| self.accept(rules, solved?);

        if !all_pins.is_empty()
            && let Some(held) = accept(solve(&drawn, &self.start(rules, &drawn, 0.0), &all_pins))
            && miss(&held) <= self.tolerance.distance.powi(2)
        {
            return Ok(held);
        }
        let free = self.without_pins(&drawn)?;
        if all_pins.is_empty() {
            return Ok(free);
        }
        // From where the rules are obeyed, the pins can be reached without a change of sides.
        let compromise = solve(&free, &free, &all_pins);
        let nearest = compromise.as_ref().and_then(|near| solve(near, &free, &[]));
        let is_part = |pins: &&Vec<ConstraintRequest>| !pins.is_empty() && pins.len() < all_pins.len();
        let one_kind = pins.iter().filter(is_part).map(|pins| solve(&free, &free, pins));
        let mut best = free.clone();
        for other in [compromise, nearest].into_iter().chain(one_kind).filter_map(accept) {
            if miss(&other) < miss(&best) {
                best = other;
            }
        }
        Ok(best)
    }

    /// Obeys the rules without regard to what was placed.
    fn without_pins(&self, drawn: &Shape) -> Result<Shape, Vec<SourcedRule>> {
        let Cluster { points, radii, rules } = self.cluster;
        if let Some(shape) = self.obey(rules, drawn, &SHAKES) {
            return Ok(shape);
        }
        match step_by_step(self, drawn, rules) {
            Ok(found) => {
                // On the sides just found, starting from the drawing again may move less.
                let again = self.approach(rules, drawn, &found, &[]).and_then(|solved| self.accept(rules, solved));
                let moved = |shape: &Shape| self.moved(shape, points.iter().chain(radii));
                Ok(again.filter(|again| moved(again) < moved(&found)).unwrap_or(found))
            }
            Err(contradicting) => self.obey(rules, drawn, &HARD_SHAKES).ok_or(contradicting),
        }
    }

    /// Moves a shape until it obeys the rules, each on the side where the geometry lies.
    pub fn obey(&self, rules: &[SourcedRule], from: &Shape, shakes: &[f64]) -> Option<Shape> {
        shakes.iter().find_map(|shake| {
            let start = self.start(rules, from, *shake);
            self.accept(rules, self.attempt(&start, &self.equations(rules, &start))?)
        })
    }

    /// As `obey`, with one more rule that is taken on its other side.
    pub fn obey_across(&self, rules: &[SourcedRule], across: SourcedRule, from: &Shape) -> Option<Shape> {
        let all = [rules, &[across]].concat();
        let start = self.start(&all, from, 0.0);
        let mut equations = self.equations(rules, &start);
        equations.extend(self.unknowns.equations(self.frame.rule(across.rule), &start, true));
        self.accept(&all, self.attempt(&start, &equations)?)
    }

    /// Starts at `from`, looks for the rules on the sides where `sides` is, and tries to hold the
    /// pins. Ends in a compromise if not everything can be obeyed.
    pub fn approach(
        &self,
        rules: &[SourcedRule],
        from: &Shape,
        sides: &Shape,
        pins: &[ConstraintRequest],
    ) -> Option<Shape> {
        self.attempt(&self.start(rules, from, 0.0), &[self.equations(rules, sides).as_slice(), pins].concat())
    }

    pub fn obeys(&self, rules: &[SourcedRule], shape: &Shape) -> bool {
        let measured = Measured { shape, tolerance: self.tolerance };
        rules.iter().all(|rule| !measured.is_broken(rule.rule))
    }

    /// The solver's result in millimetres, if it settled at all. It may still break rules.
    fn attempt(&self, start: &Shape, equations: &[ConstraintRequest]) -> Option<Shape> {
        let run = |guesses, convergence| kcl_ezpz::solve(equations, guesses, config(convergence)).ok();
        let settled = self.unknowns.shape(run(self.unknowns.guesses(start), SETTLED)?.final_values());
        let exact = run(self.unknowns.guesses(&settled), EXACT);
        let solved = exact.map_or(settled, |outcome| self.unknowns.shape(outcome.final_values()));
        Some(self.to_millimeters(&solved))
    }

    /// The solved shape as it will be stored, if it obeys the rules.
    fn accept(&self, rules: &[SourcedRule], solved: Shape) -> Option<Shape> {
        // On a very short line even the rounding can be too much for a rule.
        let candidates = [self.rounded(&solved), solved];
        candidates.into_iter().map(|shape| self.drawn.reread(shape)).find(|shape| self.obeys(rules, shape))
    }

    /// Whatever moved less than the rounding keeps its drawn value.
    fn rounded(&self, solved: &Shape) -> Shape {
        let drawn = &self.drawn.shape;
        let round = |solved: f64, drawn: f64| {
            let is_same = (solved - drawn).abs() < 0.5 / STEPS_PER_MM;
            if is_same { drawn } else { (solved * STEPS_PER_MM).round() / STEPS_PER_MM }
        };
        let points = solved.points.iter().map(|(id, [x, y])| {
            let [drawn_x, drawn_y] = drawn.points[id];
            (*id, [round(*x, drawn_x), round(*y, drawn_y)])
        });
        let radii = solved.radii.iter().map(|(id, radius)| (*id, round(*radius, drawn.radii[id])));
        Shape { points: points.collect(), radii: radii.collect() }
    }

    /// How far some points and radii are from where they were drawn, as a sum of squares. Those
    /// that are not in this cluster do not count.
    fn moved<'b>(&self, shape: &Shape, which: impl IntoIterator<Item = &'b EntityId>) -> f64 {
        let drawn = &self.drawn.shape;
        let by = |id: &EntityId| match (shape.points.get(id), shape.radii.get(id)) {
            (Some(at), _) => distance(*at, drawn.points[id]),
            (_, Some(radius)) => radius - drawn.radii[id],
            _ => 0.0,
        };
        which.into_iter().map(|id| by(id).powi(2)).sum()
    }

    fn equations(&self, rules: &[SourcedRule], sides: &Shape) -> Vec<ConstraintRequest> {
        rules.iter().flat_map(|rule| self.unknowns.equations(self.frame.rule(rule.rule), sides, false)).collect()
    }

    /// Where the solver starts, in working units.
    fn start(&self, rules: &[SourcedRule], from: &Shape, shake: f64) -> Shape {
        let mut start = self.to_working_units(from);
        for (index, at) in start.points.values_mut().enumerate() {
            let [x, y] = scatter(index);
            *at = [at[0] + x * shake, at[1] + y * shake];
        }
        for (index, [a, b]) in rules.iter().flat_map(|rule| rule.rule.spans()).enumerate() {
            let [x, y] = start.points[&a];
            if let Some(at) = start.points.get_mut(&b).filter(|at| (at[0] - x).hypot(at[1] - y) < TOGETHER) {
                let [dx, dy] = scatter(index);
                *at = [x + dx, y + dy];
            }
        }
        for radius in start.radii.values_mut().filter(|radius| **radius < TOGETHER) {
            *radius = 1e-3 * WORKING_SIZE;
        }
        start
    }

    fn drawn_part(&self) -> Shape {
        let drawn = &self.drawn.shape;
        let points = self.cluster.points.iter().map(|id| (*id, drawn.points[id]));
        let radii = self.cluster.radii.iter().map(|id| (*id, drawn.radii[id]));
        Shape { points: points.collect(), radii: radii.collect() }
    }

    fn to_working_units(&self, shape: &Shape) -> Shape {
        let points = shape.points.iter().map(|(id, at)| (*id, self.frame.point(*at)));
        let radii = shape.radii.iter().map(|(id, radius)| (*id, self.frame.length(*radius)));
        Shape { points: points.collect(), radii: radii.collect() }
    }

    fn to_millimeters(&self, shape: &Shape) -> Shape {
        let points = shape.points.iter().map(|(id, at)| (*id, self.frame.point_back(*at)));
        let radii = shape.radii.iter().map(|(id, radius)| (*id, self.frame.length_back(*radius)));
        Shape { points: points.collect(), radii: radii.collect() }
    }

    /// The points and radii that can still move. Where that cannot be found out, all count that no
    /// rule holds by itself, so that nothing unchecked passes for fully constrained.
    fn movable(&self, solved: &Shape) -> Vec<EntityId> {
        let Cluster { points, radii, rules } = self.cluster;
        let start = self.to_working_units(solved);
        let guesses = self.unknowns.guesses(&start);
        if guesses.len() <= MAX_ANALYSED {
            match kcl_ezpz::solve_analysis(&self.equations(rules, &start), guesses, config(SETTLED)) {
                Ok(outcome) => return self.unknowns.owners(outcome.analysis.underconstrained()),
                Err(failure) => {
                    tracing::warn!(error = %failure.error(), "the freedom of a solved sketch could not be analysed");
                }
            }
        }
        let held = rules.iter().filter_map(|rule| match rule.rule {
            Rule::Fixed(id, _) => Some(id),
            Rule::Radius(round, _) => Some(round.id),
            _ => None,
        });
        let held: BTreeSet<EntityId> = held.collect();
        points.iter().chain(radii).copied().filter(|id| !held.contains(id)).collect()
    }
}

fn config(convergence: f64) -> Config {
    Config::default().with_max_iterations(MAX_ITERATIONS).with_convergence_tolerance(convergence)
}

/// Well-spread, repeatable offsets of about one unit.
fn scatter(index: usize) -> [f64; 2] {
    const GOLDEN_ANGLE: f64 = 2.399_963_229_728_653;
    let (sine, cosine) = ((index as f64 + 0.5) * GOLDEN_ANGLE).sin_cos();
    [cosine, sine]
}
