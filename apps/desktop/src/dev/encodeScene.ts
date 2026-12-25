import type { SceneHeader, Transform } from "../shared/contract";
import type { Solid } from "./solids";

export interface PlacedSolid {
  id: string;
  solid: Solid;
  placement: Transform | undefined;
  color?: [number, number, number, number];
}

const OF_PARTS = [0.62, 0.68, 0.74, 1];

/** Writes what the `scene_changes` command answers: a JSON header and the renderer's own format. */
export function encodeSceneChanges(header: SceneHeader, bodies: PlacedSolid[]): ArrayBuffer {
  const out = new Writer();
  out.text(JSON.stringify(header), false);
  out.raw(new TextEncoder().encode("ASM1"));
  out.u32(bodies.length);
  for (const { id, solid, placement, color = OF_PARTS } of bodies) {
    out.text(id, true);
    for (const value of [...matrixOf(placement), ...color]) out.f32(value);
    out.floats(solid.positions);
    out.floats(solid.normals);
    out.u32(solid.positions.length / 3);
    for (let index = 0; index < solid.positions.length / 3; index += 1) out.u32(index);
    out.ranges(solid.faces);
    out.floats(solid.edgePoints);
    out.ranges(solid.edges);
  }
  return out.finish();
}

function matrixOf(placement: Transform | undefined): number[] {
  const [x, y, z, w] = placement?.rotation ?? [0, 0, 0, 1];
  const [tx, ty, tz] = placement?.translation ?? [0, 0, 0];
  return [
    1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w), 0,
    2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w), 0,
    2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y), 0,
    tx, ty, tz, 1,
  ];
}

class Writer {
  private bytes: number[] = [];

  raw(bytes: Uint8Array): void {
    for (const byte of bytes) this.bytes.push(byte);
  }

  u32(value: number): void {
    this.bytes.push(value & 255, (value >> 8) & 255, (value >> 16) & 255, (value >> 24) & 255);
  }

  f32(value: number): void {
    this.raw(new Uint8Array(new Float32Array([value]).buffer));
  }

  floats(values: number[]): void {
    this.u32(values.length);
    for (const value of values) this.f32(value);
  }

  ranges(ranges: { start: number; count: number }[]): void {
    this.u32(ranges.length);
    for (const { start, count } of ranges) {
      this.u32(start);
      this.u32(count);
    }
  }

  text(text: string, isPadded: boolean): void {
    const bytes = new TextEncoder().encode(text);
    this.u32(bytes.length);
    this.raw(bytes);
    if (isPadded) this.raw(new Uint8Array((4 - (bytes.length % 4)) % 4));
  }

  finish(): ArrayBuffer {
    return new Uint8Array(this.bytes).buffer;
  }
}
