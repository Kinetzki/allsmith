import type { DisplayUnits, EdgeInfo, FaceInfo, Part } from "../../../shared/contract";
import { bodyName } from "../../../shared/model/lookup";
import { clearSelection, type PickedShape, useSelection } from "../../../shared/state/selection";
import { useProject } from "../../../shared/state/session";
import { usePartTopology } from "../../../shared/state/topology";
import { formatArea, formatLengthWithUnit, formatVolume } from "../../../shared/units/length";
import { IconButton, Section } from "../../../shared/ui";

const SURFACES: Record<FaceInfo["surface"], string> = {
  plane: "Flat",
  cylinder: "Cylinder",
  cone: "Cone",
  sphere: "Sphere",
  torus: "Torus",
  other: "Freeform",
};

const CURVES: Record<EdgeInfo["curve"], string> = { line: "Straight", circle: "Round", other: "Freeform" };

/** Measurements of what is selected, or of the whole part. */
export function SelectionInfo({ part }: { part: Part | undefined }) {
  const units = useProject()?.units ?? "millimeters";
  const shapes = useSelection((state) => state.shapes);
  if (shapes.length === 0) return part ? <PartInfo part={part} units={units} /> : null;
  return (
    <Section
      title={shapes.length === 1 ? "Selection" : `Selection (${shapes.length})`}
      actions={<IconButton icon="close" label="Clear the selection" onClick={clearSelection} />}
    >
      {shapes.map((shape) => (
        <ShapeFacts key={`${shape.sceneBody}/${shape.kind}/${shape.index}`} shape={shape} units={units} />
      ))}
    </Section>
  );
}

function ShapeFacts({ shape: { info }, units }: { shape: PickedShape; units: DisplayUnits }) {
  const facts =
    "surface" in info
      ? [["Face", SURFACES[info.surface]], ["Area", formatArea(info.area, units)]]
      : [["Edge", CURVES[info.curve]], ["Length", formatLengthWithUnit(info.length, units)]];
  if (info.radius !== null) {
    facts.push(["Radius", formatLengthWithUnit(info.radius, units)]);
    facts.push(["Diameter", formatLengthWithUnit(info.radius * 2, units)]);
  }
  return <Facts facts={facts} />;
}

function PartInfo({ part, units }: { part: Part; units: DisplayUnits }) {
  const topology = usePartTopology(part.id);
  if (!topology || topology.bodies.length === 0) return null;
  return topology.bodies.map(({ body, volume, area, bounds_min: min, bounds_max: max }) => {
    const size = [0, 1, 2].map((axis) => formatLengthWithUnit((max[axis] ?? 0) - (min[axis] ?? 0), units));
    return (
      <Section key={`${body.feature}:${body.index}`} title={`Body from ${bodyName(part.features, body)}`}>
        <Facts
          facts={[
            ["Size", size.join(" × ")],
            ["Volume", formatVolume(volume, units)],
            ["Surface", formatArea(area, units)],
          ]}
        />
      </Section>
    );
  });
}

function Facts({ facts }: { facts: (string | undefined)[][] }) {
  return (
    <dl className="ui-facts">
      {facts.map(([name, value]) => (
        <div key={name} style={{ display: "contents" }}>
          <dt>{name}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
