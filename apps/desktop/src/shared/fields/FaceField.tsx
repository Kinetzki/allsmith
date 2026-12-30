import type { ShapeRef } from "../contract";
import type { PickedShape } from "../state/selection";
import { ShapesField } from "./ShapesField";
import type { IsLost } from "./useLostShapes";

interface FaceFieldProps {
  label: string;
  value: ShapeRef | undefined;
  onChange(value: ShapeRef | undefined): void;
  prompt?: string;
  /** Says why a face does not fit, or nothing when it does. */
  refuse?(face: PickedShape): string | undefined;
  autoPick?: boolean;
  isLost: IsLost | undefined;
  error: string | undefined;
}

/** One face, picked in the 3D view. */
export const FaceField = ({ value, onChange, prompt = "Pick a flat face", autoPick = true, ...rest }: FaceFieldProps) => (
  <ShapesField
    {...rest}
    {...{ prompt, autoPick }}
    accepts={["face"]}
    single
    value={value ? [{ instance: null, shape: value }] : []}
    onChange={([target]) => onChange(target?.shape)}
  />
);

export const refuseCurved = (shape: PickedShape): string | undefined =>
  "surface" in shape.info && shape.info.surface === "plane" ? undefined : "Pick a flat face.";
