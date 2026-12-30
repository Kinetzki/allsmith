import type { Joint, JointMotion } from "../../../shared/contract";
import type { Option } from "../../../shared/ui";

export type MotionType = JointMotion["type"];

export const MOTION_NAMES: Record<MotionType, string> = {
  rigid: "Rigid",
  revolute: "Revolute",
  slider: "Slider",
  cylindrical: "Cylindrical",
  planar: "Planar",
};

export const jointName = ({ name, motion }: Joint): string => name || MOTION_NAMES[motion.type];

export const MOTION_OPTIONS: Option<MotionType>[] = [
  { value: "rigid", label: "Rigid" },
  { value: "revolute", label: "Revolute (turns)" },
  { value: "slider", label: "Slider (moves)" },
  { value: "cylindrical", label: "Cylindrical (turns and moves)" },
  { value: "planar", label: "Planar (moves on a plane)" },
];

export const MOTION_VALUES: Record<MotionType, { key: string; label: string; isAngle: boolean }[]> = {
  rigid: [],
  revolute: [{ key: "angle", label: "Angle", isAngle: true }],
  slider: [{ key: "distance", label: "Distance", isAngle: false }],
  cylindrical: [
    { key: "angle", label: "Angle", isAngle: true },
    { key: "distance", label: "Distance", isAngle: false },
  ],
  planar: [
    { key: "x", label: "X", isAngle: false },
    { key: "y", label: "Y", isAngle: false },
    { key: "angle", label: "Angle", isAngle: true },
  ],
};

export type MotionNumbers = Record<string, number | undefined>;

export const numbersOf = (motion: JointMotion): MotionNumbers =>
  Object.fromEntries(MOTION_VALUES[motion.type].map(({ key }) => [key, (motion as Record<string, unknown>)[key] as number]));

/** Undefined while a number is missing. Values that a new motion type does not have yet start at zero. */
export function toMotion(type: MotionType, numbers: MotionNumbers): JointMotion | undefined {
  const values = MOTION_VALUES[type].map(({ key }) => [key, key in numbers ? numbers[key] : 0] as const);
  if (values.some(([, value]) => value === undefined)) return undefined;
  return { type, ...Object.fromEntries(values) } as JointMotion;
}
