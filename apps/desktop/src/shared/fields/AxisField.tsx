import type { AxisRef, DisplayUnits, Feature, PartState } from "../contract";
import { distance2, type Vec2 } from "../geometry/vector";
import { type Option, Select } from "../ui";
import { formatLengthWithUnit } from "../units/length";
import { ShapesField } from "./ShapesField";
import type { IsLost } from "./useLostShapes";

/** Where the lines come from that can be an axis. */
export interface AxisSources {
  /** The steps before the one that needs the axis. */
  earlier: Feature[];
  /** Where the points of every sketch are. */
  points: PartState["sketch_points"] | undefined;
}

interface AxisFieldProps extends AxisSources {
  label: string;
  value: AxisRef | undefined;
  onChange(value: AxisRef | undefined): void;
  units: DisplayUnits;
  /** Whether clicks in the 3D view go to the edge first. */
  autoPick?: boolean;
  isLost: IsLost | undefined;
  error?: string;
}

const FIXED = [
  { value: "x", label: "X axis" },
  { value: "y", label: "Y axis" },
  { value: "z", label: "Z axis" },
  { value: "edge", label: "An edge" },
] as const;

/** A model axis, a line of an earlier sketch or an edge. `undefined` while the edge is not picked. */
export function AxisField(props: AxisFieldProps) {
  const { label, value, onChange, earlier, points, units, autoPick = true, isLost, error } = props;
  const chosen = value?.type === "sketch_line" ? `${value.sketch}/${value.line}` : (value?.type ?? "edge");
  return (
    <>
      <Select
        label={label}
        value={chosen}
        options={[...FIXED, ...sketchLines(earlier, points, units)]}
        error={chosen === "edge" ? undefined : error}
        onChange={(next) => {
          if (next === "edge") return onChange(undefined);
          if (next === "x" || next === "y" || next === "z") return onChange({ type: next });
          const [sketch = "", line = ""] = next.split("/");
          onChange({ type: "sketch_line", sketch, line });
        }}
      />
      {chosen === "edge" && (
        <ShapesField
          label="Edge"
          accepts={["edge"]}
          single
          autoPick={autoPick}
          refuse={({ info }) => ("curve" in info && info.curve !== "other" ? undefined : "Pick a straight or round edge.")}
          isLost={isLost}
          prompt="Pick a straight or round edge"
          value={value?.type === "edge" ? [{ instance: null, shape: value.edge }] : []}
          onChange={([target]) => onChange(target && { type: "edge", edge: target.shape })}
          error={error}
        />
      )}
    </>
  );
}

function sketchLines(features: Feature[], points: AxisSources["points"], units: DisplayUnits): Option<string>[] {
  return features.flatMap(({ id, name, kind }) => {
    if (kind.type !== "sketch") return [];
    const { entities } = kind.sketch;
    const at = (point: string): Vec2 => {
      const geometry = entities.find((entity) => entity.id === point)?.geometry;
      return points?.[id]?.[point] ?? (geometry?.type === "point" ? geometry.at : [0, 0]);
    };
    const lines = entities.flatMap((entity) => (entity.geometry.type === "line" ? [{ ...entity, geometry: entity.geometry }] : []));
    return lines.map(({ id: line, construction, geometry: { start, end } }, index) => {
      const length = formatLengthWithUnit(distance2(at(start), at(end)), units);
      const label = `${name}: ${construction ? "construction line" : "line"} ${index + 1}, ${length}`;
      return { value: `${id}/${line}`, label };
    });
  });
}
