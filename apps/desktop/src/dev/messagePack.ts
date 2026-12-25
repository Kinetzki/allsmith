type Packable = string | number | Uint8Array | Packable[] | { [name: string]: Packable };

/** Writes what the app writes with MessagePack: names, texts, numbers, rows of bytes, lists and records. */
export function pack(value: Packable): number[] {
  if (typeof value === "number") {
    const isByte = Number.isInteger(value) && value >= 0 && value < 256;
    return isByte ? [0xcc, value] : [0xcb, ...bigEndian(8, (view) => view.setFloat64(0, value))];
  }
  if (typeof value === "string") {
    const bytes = new TextEncoder().encode(value);
    return [0xda, ...bigEndian(2, (view) => view.setUint16(0, bytes.length)), ...bytes];
  }
  if (value instanceof Uint8Array) return [0xc6, ...lengthOf(value), ...value];
  if (Array.isArray(value)) return [0xdd, ...lengthOf(value), ...value.flatMap(pack)];
  const entries = Object.entries(value);
  return [0xdf, ...lengthOf(entries), ...entries.flatMap(([name, content]) => [...pack(name), ...pack(content)])];
}

const lengthOf = ({ length }: ArrayLike<unknown>) => bigEndian(4, (view) => view.setUint32(0, length));

function bigEndian(size: number, write: (view: DataView) => void): Uint8Array {
  const view = new DataView(new ArrayBuffer(size));
  write(view);
  return new Uint8Array(view.buffer);
}
