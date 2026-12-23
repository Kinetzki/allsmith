//! Common outlines in one line each. They become ordinary labelled entities and constraints.

use allsmith_doc_model::Point2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{errors, labels::check_label, tool::Outcome};

/// The longest label a shape adds, `.constraint_width` and the like, has to fit as well.
const MAX_LABEL_CHARS: usize = 32;

/// `label` names the parts of the shape in the reply and in this call's constraints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Shape {
    /// Four lines `<label>.bottom`, `.right`, `.top`, `.left` between the points `.bottom_left`,
    /// `.bottom_right`, `.top_right`, `.top_left`. Fully constrained: change its size later with
    /// the constraints `.width` and `.height`, and its place with `.position`, which fixes
    /// `.bottom_left`.
    Rectangle {
        label: String,
        /// Lower left corner in sketch coordinates.
        min: Point2,
        /// Upper right corner in sketch coordinates.
        max: Point2,
    },
    /// Circle `<label>` around the point `<label>.center`. Fully constrained by `.radius` and
    /// `.position`.
    Circle { label: String, center: Point2, radius: f64 },
    /// Lines `<label>.line_1`, `.line_2` and so on through the points `.point_1`, `.point_2` and so
    /// on. No constraints are added, and the points stay where you put them.
    Polyline {
        label: String,
        points: Vec<Point2>,
        /// Joins the last point to the first one.
        #[serde(default = "closed_by_default")]
        closed: bool,
    },
}

fn closed_by_default() -> bool {
    true
}

/// Entities and constraints as the raw arguments of `add_sketch` hold them.
#[derive(Debug, Default)]
pub struct Outline {
    pub entities: Vec<Value>,
    pub constraints: Vec<Value>,
}

impl Outline {
    pub fn add(&mut self, shape: &Shape) -> Outcome<()> {
        match shape {
            Shape::Rectangle { label, min, max } => self.rectangle(checked(label)?, *min, *max),
            Shape::Circle { label, center, radius } => {
                self.circle(checked(label)?, *center, *radius);
                Ok(())
            }
            Shape::Polyline { label, points, closed } => self.polyline(checked(label)?, points, *closed),
        }
    }

    fn rectangle(&mut self, label: &str, min: Point2, max: Point2) -> Outcome<()> {
        let [left, bottom] = min;
        let [right, top] = max;
        let (width, height) = (right - left, top - bottom);
        if !(width > 0.0 && height > 0.0) {
            return Err(errors::invalid(format!(
                "the rectangle `{label}` needs a max above and to the right of its min"
            )));
        }
        let part = |name: &str| format!("{label}.{name}");
        self.point(part("bottom_left"), [left, bottom]);
        self.point(part("bottom_right"), [right, bottom]);
        self.point(part("top_right"), [right, top]);
        self.point(part("top_left"), [left, top]);
        self.line(part("bottom"), part("bottom_left"), part("bottom_right"));
        self.line(part("right"), part("bottom_right"), part("top_right"));
        self.line(part("top"), part("top_right"), part("top_left"));
        self.line(part("left"), part("top_left"), part("bottom_left"));
        for (side, rule) in
            [("bottom", "horizontal"), ("top", "horizontal"), ("left", "vertical"), ("right", "vertical")]
        {
            self.constrain(part(&format!("{side}_{rule}")), json!({ "type": rule, "line": part(side) }));
        }
        let corner = part("bottom_left");
        self.constrain(
            part("width"),
            json!({ "type": "horizontal_distance", "a": corner, "b": part("bottom_right"), "value": width }),
        );
        self.constrain(
            part("height"),
            json!({ "type": "vertical_distance", "a": corner, "b": part("top_left"), "value": height }),
        );
        self.constrain(part("position"), json!({ "type": "fixed", "point": corner, "at": min }));
        Ok(())
    }

    fn circle(&mut self, label: &str, center: Point2, radius: f64) {
        let middle = format!("{label}.center");
        self.point(middle.clone(), center);
        self.entity(label.to_owned(), json!({ "type": "circle", "center": middle, "radius": radius }));
        self.constrain(format!("{label}.radius"), json!({ "type": "radius", "curve": label, "value": radius }));
        self.constrain(format!("{label}.position"), json!({ "type": "fixed", "point": middle, "at": center }));
    }

    fn polyline(&mut self, label: &str, points: &[Point2], closed: bool) -> Outcome<()> {
        let needed = if closed { 3 } else { 2 };
        if points.len() < needed {
            return Err(errors::invalid(format!("the polyline `{label}` needs at least {needed} points")));
        }
        let point = |index: usize| format!("{label}.point_{}", index % points.len() + 1);
        for (index, at) in points.iter().enumerate() {
            self.point(point(index), *at);
        }
        let lines = if closed { points.len() } else { points.len() - 1 };
        for index in 0..lines {
            self.line(format!("{label}.line_{}", index + 1), point(index), point(index + 1));
        }
        Ok(())
    }

    fn point(&mut self, id: String, at: Point2) {
        self.entity(id, json!({ "type": "point", "at": at }));
    }

    fn line(&mut self, id: String, start: String, end: String) {
        self.entity(id, json!({ "type": "line", "start": start, "end": end }));
    }

    fn entity(&mut self, id: String, geometry: Value) {
        self.entities.push(json!({ "id": id, "geometry": geometry }));
    }

    fn constrain(&mut self, id: String, rule: Value) {
        self.constraints.push(json!({ "id": id, "rule": rule }));
    }
}

fn checked(label: &str) -> Outcome<&str> {
    check_label(label)?;
    if label.len() > MAX_LABEL_CHARS {
        return Err(errors::invalid(format!("the label of a shape may have up to {MAX_LABEL_CHARS} characters")));
    }
    Ok(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline(shapes: Value) -> Outcome<Outline> {
        let shapes: Vec<Shape> = serde_json::from_value(shapes).unwrap();
        let mut outline = Outline::default();
        shapes.iter().try_for_each(|shape| outline.add(shape))?;
        Ok(outline)
    }

    fn ids(items: &[Value]) -> Vec<&str> {
        items.iter().filter_map(|item| item["id"].as_str()).collect()
    }

    #[test]
    fn a_rectangle_is_four_joined_lines_with_as_many_rules_as_freedoms() {
        let drawn = outline(json!([{ "type": "rectangle", "label": "r", "min": [1, 2], "max": [11, 7] }])).unwrap();
        assert_eq!(
            ids(&drawn.entities),
            ["r.bottom_left", "r.bottom_right", "r.top_right", "r.top_left", "r.bottom", "r.right", "r.top", "r.left"]
        );
        assert_eq!(drawn.entities[2]["geometry"], json!({ "type": "point", "at": [11.0, 7.0] }));
        assert_eq!(
            drawn.entities[7]["geometry"],
            json!({ "type": "line", "start": "r.top_left", "end": "r.bottom_left" })
        );
        let rule = |id: &str| drawn.constraints.iter().find(|item| item["id"] == id).unwrap()["rule"].clone();
        assert_eq!(rule("r.width")["value"], 10.0);
        assert_eq!(rule("r.height")["value"], 5.0);
        assert_eq!(rule("r.position"), json!({ "type": "fixed", "point": "r.bottom_left", "at": [1.0, 2.0] }));
        // Eight coordinates: four sides, two sizes, and the fixed corner counts twice.
        assert_eq!(drawn.constraints.len(), 7);
    }

    #[test]
    fn circles_and_polylines() {
        let drawn = outline(json!([
            { "type": "circle", "label": "c", "center": [3, 4], "radius": 2 },
            { "type": "polyline", "label": "p", "points": [[0, 0], [4, 0], [0, 4]] },
            { "type": "polyline", "label": "q", "points": [[0, 0], [4, 0], [0, 4]], "closed": false },
        ]))
        .unwrap();
        assert_eq!(drawn.entities[1]["geometry"], json!({ "type": "circle", "center": "c.center", "radius": 2.0 }));
        assert_eq!(ids(&drawn.constraints), ["c.radius", "c.position"]);
        let last_line = |label: &str| {
            let lines: Vec<_> =
                drawn.entities.iter().filter(|item| ids(&[(*item).clone()])[0].starts_with(label)).collect();
            lines.last().unwrap()["geometry"].clone()
        };
        assert_eq!(last_line("p."), json!({ "type": "line", "start": "p.point_3", "end": "p.point_1" }));
        assert_eq!(last_line("q."), json!({ "type": "line", "start": "q.point_2", "end": "q.point_3" }));
    }

    #[test]
    fn t_tools_02_impossible_shapes_are_refused() {
        for (shape, expected) in [
            (json!({ "type": "rectangle", "label": "r", "min": [5, 0], "max": [5, 5] }), "max above and to the right"),
            (json!({ "type": "polyline", "label": "p", "points": [[0, 0], [1, 1]] }), "at least 3 points"),
            (json!({ "type": "polyline", "label": "p", "points": [[0, 0]], "closed": false }), "at least 2 points"),
            (json!({ "type": "circle", "label": "a b", "center": [0, 0], "radius": 1 }), "letters, digits"),
            (json!({ "type": "circle", "label": "x".repeat(33), "center": [0, 0], "radius": 1 }), "up to 32"),
        ] {
            let error = outline(json!([shape])).unwrap_err();
            assert_eq!(error.code, "INVALID_ARGS");
            assert!(error.message.contains(expected), "{} does not contain {expected}", error.message);
        }
    }
}
