import type { DisplayUnits, EdgeInfo, FaceInfo, MeasuredThing, ModelRef, Part } from "../../../shared/contract";
import { bodyName } from "../../../shared/model/lookup";
import { clearSelection, type PickedShape, useSelection } from "../../../shared/state/selection";
import { useProject, useSession } from "../../../shared/state/session";
import { usePartTopology } from "../../../shared/state/topology";
import { formatArea, formatLengthWithUnit, formatVolume } from "../../../shared/units/length";
import { type Fact, Facts, IconButton, Section } from "../../../shared/ui";
import { Between } from "./Between";
import { Look } from "./Look";

const SURFACES: Record<FaceInfo["surface"], string> = {
  plane: "Flat",
  cylinder: "Cylinder",
  cone: "Cone",
  sphere: "Sphere",
  torus: "Torus",
  other: "Freeform",
};

const CURVES: Record<EdgeInfo["curve"], string> = { line: "Straight", circle: "Round", other: "Freeform" };

const toThing = ({ instance, info }: PickedShape): MeasuredThing => ({ instance, component: null, shape: info.reference });

interface SelectionInfoProps {
  /** Where things are selected. */
  model: ModelRef;
  /** Has its measurements shown as long as nothing is selected. */
  part?: Part;
}

/** Measurements of what is selected, and between two shapes, or of the whole part. */
export function SelectionInfo({ model, part }: SelectionInfoProps) {
  const units = useProject()?.units ?? "millimeters";
  const shapes = useSelection((state) => state.shapes);
  if (shapes.length === 0) return part ? <PartInfo part={part} units={units} /> : null;
  const [first, second, ...others] = shapes.map(toThing);
  return (
    <Section
      title={shapes.length === 1 ? "Selection" : `Selection (${shapes.length})`}
      actions={<IconButton icon="close" label="Clear the selection" onClick={clearSelection} />}
    >
      {first && second && others.length === 0 && <Between model={model} a={first} b={second} />}
      {shapes.map((shape) => (
        <ShapeFacts key={`${shape.sceneBody}/${shape.kind}/${shape.index}`} shape={shape} units={units} />
      ))}
    </Section>
  );
}

function ShapeFacts({ shape: { info }, units }: { shape: PickedShape; units: DisplayUnits }) {
  const facts: Fact[] =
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
  // The topology is away for a moment after every change, and what is being entered has to stay.
  const hasBody = useSession(({ snapshot }) => (snapshot?.parts[part.id]?.bodies.length ?? 0) > 0);
  const bodies = topology?.bodies.map(({ body, volume, area, bounds_min: min, bounds_max: max }) => {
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
  return (
    <>
      {hasBody && <Look key={part.id} part={part} />}
      {bodies}
    </>
  );
}
