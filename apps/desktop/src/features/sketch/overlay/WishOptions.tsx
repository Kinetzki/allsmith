import type { DisplayUnits, SketchConstraint } from "../../../shared/contract";
import type { Failure } from "../../../shared/ipc/failure";
import { OVER_PICTURE } from "../../../shared/renderer/overPicture";
import { AngleInput, Checkbox, CountInput, ErrorNote, LengthInput } from "../../../shared/ui";
import { formatAngle } from "../../../shared/units/angle";
import { formatLengthWithUnit } from "../../../shared/units/length";
import { editor, useEditor } from "../editor";
import { RULE_LABELS, ruleValue } from "../model/constraints";
import { optionsIn, type ToolOptions, WISH_TOOLS, type WishTool } from "../model/wishes";

const LENGTHS: Partial<Record<WishTool, ["width" | "across" | "distance" | "radius" | "size", string]>> = {
  slot: ["width", "Width"],
  polygon: ["across", "Across flats"],
  offset: ["distance", "Distance"],
  round_corner: ["radius", "Radius"],
  bevel_corner: ["size", "Size"],
};

interface WishOptionsProps {
  tool: WishTool;
  units: DisplayUnits;
  /** What the app says against what is under the pointer. */
  refusal: Failure | undefined;
}

/** What a tool has to be told besides a place, in the corner of the picture as long as it is chosen. */
export function WishOptions({ tool, units, refusal }: WishOptionsProps) {
  const chosen = useEditor((state) => state.options);
  const dropped = useEditor((state) => state.dropped);
  const options = optionsIn(units, chosen);
  const choose = (next: Partial<ToolOptions>) => editor.set(({ options }) => ({ options: { ...options, ...next } }));
  const label = WISH_TOOLS.find((one) => one.tool === tool)?.label ?? "";
  const [length, lengthLabel] = LENGTHS[tool] ?? [];
  return (
    <div className="cv-options sk-options" role="group" aria-label={`${label} options`} {...OVER_PICTURE}>
      <strong>{label}</strong>
      {tool === "polygon" && <CountInput label="Sides" value={options.sides} onChange={(sides) => choose({ sides })} />}
      {length && lengthLabel && (
        <LengthInput
          key={length}
          label={lengthLabel}
          units={units}
          value={options[length]}
          onChange={(value) => choose({ [length]: value })}
        />
      )}
      {tool === "polygon" && <AngleInput label="Turn" value={options.turn} onChange={(turn) => choose({ turn })} />}
      {tool === "offset" && (
        <>
          <Checkbox label="Other side" value={options.isOtherSide} onChange={(isOtherSide) => choose({ isOtherSide })} />
          <Checkbox label="Closed wall" value={options.isWall} onChange={(isWall) => choose({ isWall })} />
        </>
      )}
      {dropped.length > 0 && <p role="status">Went with it: {dropped.map((rule) => nameOf(rule, units)).join(", ")}.</p>}
      {refusal && <ErrorNote>{refusal.message}</ErrorNote>}
    </div>
  );
}

function nameOf({ rule }: SketchConstraint, units: DisplayUnits): string {
  const label = RULE_LABELS[rule.type].label.toLowerCase();
  const value = ruleValue(rule);
  if (!value) return label;
  return `${label} ${value.isAngle ? `${formatAngle(value.amount)}°` : formatLengthWithUnit(value.amount, units)}`;
}
