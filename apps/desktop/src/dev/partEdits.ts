import type {
  CircuitSymbol,
  ComponentModel,
  Footprint,
  FootprintEdit,
  Pad,
  PadRow,
  PadShape,
  PinRow,
  Size,
  SymbolEdit,
} from "../shared/contract";
import { checkZeroOrMore } from "./boardChecks";
import { refusal } from "./refusal";
import { sizeOf } from "./standing";

const invalid = (field: string, reason: string) =>
  refusal("INVALID_ARGS", `invalid value for ${field}: ${reason}`, { field });

/** Corrects a symbol like the app does. Numbers in the edits are those before the change. Returns the new ones by the old. */
export function editSymbol(symbol: CircuitSymbol, edits: SymbolEdit[]): Map<string, string> {
  const pins = symbol.units.flatMap((unit) => unit.pins);
  const rows = new Map<string, PinRow>();
  for (const edit of edits) {
    if (edit.type === "set_pin") {
      if (!pins.some(({ number }) => number === edit.number)) throw refusal("NOT_FOUND", `pin ${edit.number} does not exist`);
      rows.set(edit.number, edit.pin);
    } else {
      const { type: _, ...texts } = edit;
      Object.assign(symbol, texts);
    }
  }
  const owners = new Map<string, string>();
  for (const pin of pins) {
    const old = pin.number;
    Object.assign(pin, rows.get(old));
    if (!pin.number.trim()) throw invalid("units[0].pins[0].number", "must not be empty");
    if ((owners.get(pin.number) ?? old) !== old) throw invalid("edits", `two pins would have the number ${pin.number}`);
    owners.set(pin.number, old);
  }
  return new Map([...rows].flatMap(([old, { number }]) => (old === number ? [] : [[old, number] as const])));
}

export function editFootprint(footprint: Footprint, edits: FootprintEdit[]): void {
  edits.forEach((edit, place) => {
    switch (edit.type) {
      case "set_pad": {
        const pad = footprint.pads[edit.index];
        if (!pad) throw refusal("NOT_FOUND", `pad ${edit.index} does not exist`);
        setPad(pad, edit.pad, `edits[${place}].pad`);
        return;
      }
      case "set_height":
        if (edit.height !== null) {
          checkZeroOrMore("height", edit.height, 1000, (path, reason) => invalid(`edits[${place}].${path}`, reason));
        }
        footprint.height = edit.height;
        return;
      case "set_description":
        footprint.description = edit.description;
        return;
      case "place_shape":
        if (edit.place.scale.includes(0)) throw invalid(`edits[${place}].place.scale`, "must not be 0");
        Object.assign(shapeOf(footprint, edit.index), edit.place);
        return;
      case "remove_shape":
        shapeOf(footprint, edit.index);
        footprint.models.splice(edit.index, 1);
        return;
      case "describe_shape": {
        const { type: _, index, ...words } = edit;
        const { origin } = shapeOf(footprint, index);
        if (origin?.type !== "file") throw invalid(`edits[${place}].index`, "only a 3D shape from a file has a source");
        Object.assign(origin, words);
      }
    }
  });
}

export function shapeOf({ models }: Footprint, index: number): ComponentModel {
  const shape = models[index];
  if (!shape) throw refusal("NOT_FOUND", `3D shape ${index} does not exist`);
  return shape;
}

function setPad(pad: Pad, { number, at, size, angle, hole }: PadRow, path: string): void {
  if (size.some((side) => side <= 0 || side > 1000)) throw invalid(`${path}.size`, "must be above 0 and at most 1000 mm");
  if (size.join() !== sizeOf(pad).join()) pad.shape = resized(pad.shape, size, path);
  if ((hole === null) !== (pad.hole === null)) {
    Object.assign(pad, hole ? { kind: "through", layers: ["*.Cu", "*.Mask"] } : { kind: "surface", layers: ["F.Cu", "F.Mask", "F.Paste"] });
    pad.offset = [0, 0];
  }
  Object.assign(pad, { number, at, angle, hole });
}

function resized(shape: PadShape, size: Size, path: string): PadShape {
  const isSquare = size[0] === size[1];
  switch (shape.type) {
    case "circle":
      return isSquare ? { type: "circle", diameter: size[0] } : { type: "oval", size };
    case "oval":
    case "rectangle":
      return { ...shape, size };
    case "rounded":
      return { ...shape, size, radius: (shape.radius * Math.min(...size)) / Math.min(...shape.size) };
    case "custom":
      throw invalid(`${path}.size`, "the shape of this pad is drawn, so its size cannot be corrected with two numbers");
  }
}
