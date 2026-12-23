/** Turns about the fixed X, then Y, then Z axis, in degrees. */
export type Turns = [number, number, number];
export type Quaternion = [number, number, number, number];

const RADIANS = Math.PI / 180;

export function toQuaternion([x, y, z]: Turns): Quaternion {
  const [cx, cy, cz] = [Math.cos((x * RADIANS) / 2), Math.cos((y * RADIANS) / 2), Math.cos((z * RADIANS) / 2)];
  const [sx, sy, sz] = [Math.sin((x * RADIANS) / 2), Math.sin((y * RADIANS) / 2), Math.sin((z * RADIANS) / 2)];
  return [
    sx * cy * cz - cx * sy * sz,
    cx * sy * cz + sx * cy * sz,
    cx * cy * sz - sx * sy * cz,
    cx * cy * cz + sx * sy * sz,
  ];
}

export function toTurns([x, y, z, w]: Quaternion): Turns {
  const sinY = Math.min(1, Math.max(-1, 2 * (w * y - z * x)));
  if (Math.abs(sinY) > 1 - 1e-9) {
    return [0, (Math.sign(sinY) * Math.PI) / 2 / RADIANS, (-Math.sign(sinY) * 2 * Math.atan2(x, w)) / RADIANS];
  }
  return [
    Math.atan2(2 * (w * x + y * z), 1 - 2 * (x * x + y * y)) / RADIANS,
    Math.asin(sinY) / RADIANS,
    Math.atan2(2 * (w * z + x * y), 1 - 2 * (y * y + z * z)) / RADIANS,
  ];
}
