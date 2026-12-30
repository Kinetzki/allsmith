import { useMemo } from "react";

import type { DisplayUnits, DxfDrawing, FlatFileKind, FlatFileUnit } from "../../../shared/contract";
import { middle2, type Vec2 } from "../../../shared/geometry/vector";
import { fileName } from "../../../shared/model/fileName";
import { OVER_PICTURE } from "../../../shared/renderer/overPicture";
import { Button, type Option, Select } from "../../../shared/ui";
import { countsInWords } from "../../../shared/units/count";
import { formatLength, formatLengthWithUnit } from "../../../shared/units/length";
import { type ChosenDxf, putDxf, readDxfIn, type SketchRef } from "../editor";
import { buildFigure } from "../model/figure";
import type { SketchView } from "../model/view";
import { outlineOf, path } from "./EntityShapes";

const UNITS: Option<FlatFileUnit>[] = [
  { value: "mm", label: "Millimetres" },
  { value: "cm", label: "Centimetres" },
  { value: "m", label: "Metres" },
  { value: "mil", label: "Mils" },
  { value: "in", label: "Inches" },
  { value: "ft", label: "Feet" },
];

/** One of each kind. More of them get an "s". */
const LEFT_OUT: Record<FlatFileKind, string> = {
  text: "text",
  dimension: "dimension",
  filling: "filled area",
  point: "point",
  picture: "picture",
  solid: "3D shape",
  spline: "incomplete spline",
  hidden: "hidden object",
  print_layout: "print layout object",
  tilted: "tilted object",
  other_file: "linked drawing",
  too_deep: "deeply nested block",
  other: "other object",
};

interface DxfOptionsProps {
  target: SketchRef;
  dxf: ChosenDxf;
  units: DisplayUnits;
}

/** What is in the chosen file, before anything of it is in the sketch. */
export function DxfOptions({ target, dxf: { path, unit, drawing }, units }: DxfOptionsProps) {
  const { names_unit, joined, left_out } = drawing;
  return (
    <div className="cv-options sk-options sk-file" role="group" aria-label="DXF file" {...OVER_PICTURE}>
      <strong>{fileName(path)}</strong>
      <p>{sizeOf(drawing, units)}</p>
      <Select
        label="File unit"
        value={unit}
        options={UNITS}
        onChange={(unit) => void readDxfIn(target, unit)}
        hint={names_unit ? undefined : "The file does not name one."}
      />
      {joined > 0 && <p>{countsInWords([[joined, "small gap"]])} closed.</p>}
      {left_out.length > 0 && (
        <p>Left out: {countsInWords(left_out.map(({ kind, count }) => [count, LEFT_OUT[kind]]))}.</p>
      )}
      <Button onClick={() => void putDxf(target, null)}>Use the file's position</Button>
    </div>
  );
}

function sizeOf({ corners: [low, high] }: DxfDrawing, units: DisplayUnits): string {
  return `${formatLength(high[0] - low[0], units)} × ${formatLengthWithUnit(high[1] - low[1], units)}`;
}

interface DxfAtPointerProps {
  drawing: DxfDrawing;
  at: Vec2;
  view: SketchView;
  construction: boolean;
}

/** What a click would insert. It is worked out for every place, because the sketch can be seen at an angle. */
export function DxfAtPointer({ drawing, at: [x, y], view, construction }: DxfAtPointerProps) {
  const outlines = useMemo(() => outlinesOf(drawing, view.perPixel), [drawing, view.perPixel]);
  const moved = outlines.map((outline) => path(outline.map(([u, v]) => [x + u, y + v]), view));
  return <path className={construction ? "sk-proposed sk-helping" : "sk-proposed"} d={moved.join("")} pointerEvents="none" />;
}

/** Around the middle of the drawing. */
function outlinesOf({ entities, corners }: DxfDrawing, perPixel: number): Vec2[][] {
  const [x, y] = middle2(...corners);
  const { shapes } = buildFigure({ entities }, undefined, "");
  return shapes
    .filter(({ type }) => type !== "point")
    .map((shape) => outlineOf(shape, perPixel).map(([u, v]): Vec2 => [u - x, v - y]));
}
