import type { ShapeRef, SurfaceKind } from "../contract";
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

const isA = (surface: SurfaceKind, { info }: PickedShape) => "surface" in info && info.surface === surface;

export const refuseCurved = (shape: PickedShape): string | undefined =>
  isA("plane", shape) ? undefined : "Pick a flat face.";

export const refuseUnlessRound = (shape: PickedShape): string | undefined =>
  isA("cylinder", shape) ? undefined : "Pick the side of a shaft or of a hole.";
