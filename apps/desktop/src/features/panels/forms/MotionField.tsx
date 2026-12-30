import type { AxisRef, DisplayUnits } from "../../../shared/contract";
import { AxisField, type AxisSources } from "../../../shared/fields/AxisField";
import { placeError, readable, type Refusal } from "../../../shared/fields/gaps";
import { type PlaneDraft, PlaneField } from "../../../shared/fields/PlaneField";
import type { IsLost } from "../../../shared/fields/useLostShapes";
import type { FormulaSlot } from "../../../shared/formula/following";
import { AngleInput, Checkbox, CountInput, FactorInput, LengthInput, Select } from "../../../shared/ui";

/** A motion while it is being entered. The axis is undefined until its edge is picked. */
export type MotionDraft =
  | { type: "move"; x: number; y: number; z: number }
  | { type: "turn"; axis: AxisRef | undefined; angle: number }
  | { type: "mirror"; plane: PlaneDraft }
  | { type: "scale"; factor: number };

const OPTIONS = [
  { value: "move", label: "Move" },
  { value: "turn", label: "Turn" },
  { value: "mirror", label: "Mirror" },
  { value: "scale", label: "Scale" },
] as const;

export const FIRST_MOTIONS: { [T in MotionDraft["type"]]: MotionDraft & { type: T } } = {
  move: { type: "move", x: 0, y: 0, z: 0 },
  turn: { type: "turn", axis: { type: "z" }, angle: 90 },
  mirror: { type: "mirror", plane: { type: "yz", offset: 0 } },
  scale: { type: "scale", factor: 1 },
};

/** Whether each copy can go further than the one before. */
export const goesOn = ({ type }: MotionDraft): boolean => type === "move" || type === "turn";

interface MotionFieldProps extends AxisSources, Refusal {
  label: string;
  value: MotionDraft;
  onChange(value: MotionDraft): void;
  units: DisplayUnits;
  formulaAt(place: string): FormulaSlot;
  isLost: IsLost | undefined;
}

export function MotionField({ label, value, onChange, ...rest }: MotionFieldProps) {
  const { units, formulaAt, isLost, earlier, points, ...refusal } = rest;
  const error = placeError(value, refusal);
  const sources = { earlier, points, units, isLost };
  return (
    <>
      <Select
        label={label}
        value={value.type}
        options={OPTIONS}
        error={error.choice}
        onChange={(type) => {
          const next = FIRST_MOTIONS[type];
          if (!goesOn(next)) formulaAt("copies").onChange(undefined);
          onChange(next);
        }}
      />
      {value.type === "move" &&
        (["x", "y", "z"] as const).map((axis) => (
          <LengthInput
            key={axis}
            label={`Along ${axis.toUpperCase()}`}
            units={units}
            value={readable(value[axis])}
            formula={formulaAt(`motion.${axis}`)}
            onChange={(distance) => onChange({ ...value, [axis]: distance ?? Number.NaN })}
            error={error.at(axis, "Enter a length.")}
          />
        ))}
      {value.type === "turn" && (
        <>
          <AxisField
            label="Around"
            value={value.axis}
            onChange={(axis) => onChange({ ...value, axis })}
            {...sources}
            error={error.at("axis", "Choose an axis.")}
          />
          <AngleInput
            label="Angle"
            value={readable(value.angle)}
            formula={formulaAt("motion.angle")}
            onChange={(angle) => onChange({ ...value, angle: angle ?? Number.NaN })}
            error={error.at("angle", "Enter an angle.")}
          />
        </>
      )}
      {value.type === "mirror" && (
        <PlaneField
          label="Across"
          value={value.plane}
          onChange={(plane) => onChange({ type: "mirror", plane })}
          formulaAt={(number) => formulaAt(`motion.plane.${number}`)}
          {...sources}
          error={error.at("plane", "Fill this in.")}
        />
      )}
      {value.type === "scale" && (
        <FactorInput
          label="Factor"
          hint="Seen from the origin of the part."
          value={readable(value.factor)}
          formula={formulaAt("motion.factor")}
          onChange={(factor) => onChange({ type: "scale", factor: factor ?? Number.NaN })}
          error={error.at("factor", "Enter a number.")}
        />
      )}
    </>
  );
}

interface CopiesFieldProps {
  label: string;
  /** Null when the body itself is moved. */
  value: number | null;
  onChange(value: number | null): void;
  /** Whether there can be more than one. */
  isMany: boolean;
  formula: FormulaSlot;
  error?: string | undefined;
}

export function CopiesField({ label, value, onChange, isMany, formula, error }: CopiesFieldProps) {
  return (
    <>
      <Checkbox
        label="Keep the original and make copies"
        value={value !== null}
        onChange={(isCopied) => {
          if (!isCopied) formula.onChange(undefined);
          onChange(isCopied ? 1 : null);
        }}
      />
      {value !== null && isMany && (
        <CountInput
          {...{ label, formula, error }}
          value={readable(value)}
          onChange={(copies) => onChange(copies ?? Number.NaN)}
        />
      )}
    </>
  );
}
