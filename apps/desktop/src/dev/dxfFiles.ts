import type {
  DxfDrawing,
  DxfInsertion,
  EntityId,
  FlatFileUnit,
  InsertedDxf,
  LeftOutOfFlatFile,
  PickedDxf,
  SketchEntity,
  SketchGeometry,
} from "../shared/contract";
import { middle2, type Vec2 } from "../shared/geometry/vector";
import { newId } from "../shared/model/ids";
import type { FakeBackend } from "./fakeBackend";
import { refusal } from "./refusal";
import { sketchIn } from "./sketchTools";

const MILLIMETRES: Record<FlatFileUnit, number> = { mm: 1, cm: 10, m: 1000, mil: 0.0254, in: 25.4, ft: 304.8 };

/** What another program has saved, in its own numbers. */
export interface DxfFile {
  path: string;
  /** Nothing when the file does not say it. */
  unit: FlatFileUnit | null;
  /** Its first corner is the lowest, and its third the highest. */
  outline: [Vec2, Vec2, Vec2, Vec2];
  holes: { center: Vec2; radius: number }[];
  /** How many ends have a small gap. */
  joined: number;
  left_out: LeftOutOfFlatFile[];
}

/** A cover of 40 by 20 around (30, 20). */
export const COVER_FILE: DxfFile = {
  path: "C:\\Downloads\\cover.dxf",
  unit: null,
  outline: [[10, 10], [50, 10], [50, 30], [10, 30]],
  holes: [{ center: [20, 20], radius: 3 }],
  joined: 2,
  left_out: [{ kind: "text", count: 3 }, { kind: "dimension", count: 1 }],
};

/** Reads DXF files and draws them into sketches, roughly as the app does. */
export class FakeDxf {
  /** What the user picks in the dialog. Nothing when they cancel it. */
  file: DxfFile | null = null;

  constructor(private readonly session: FakeBackend) {}

  pick = (): PickedDxf | null => this.file && { path: this.file.path, drawing: drawnFrom(this.file, {}) };

  read = (path: string, unit: FlatFileUnit): DxfDrawing => drawnFrom(this.named(path), { unit });

  insert(part: string, sketch: string, insertion: DxfInsertion): InsertedDxf {
    const drawing = drawnFrom(this.named(insertion.path), insertion);
    const outcome = this.session.changeWith("user", "Insert DXF file", (project) => {
      sketchIn(project, part, sketch).entities.push(...structuredClone(drawing.entities));
      return [{ type: "part", id: part }];
    });
    return { outcome, drawing };
  }

  private named(path: string): DxfFile {
    if (this.file?.path !== path) throw refusal("INVALID_ARGS", "that file was not picked in this project");
    return this.file;
  }
}

function drawnFrom(file: DxfFile, { unit, center, construction = false }: Partial<DxfInsertion>): DxfDrawing {
  const used = unit ?? file.unit ?? "mm";
  const scale = MILLIMETRES[used];
  const scaled = ([x, y]: Vec2): Vec2 => [x * scale, y * scale];
  const [low, , high] = file.outline.map(scaled) as DxfFile["outline"];
  const middle = middle2(low, high);
  const [dx, dy] = center ? [center[0] - middle[0], center[1] - middle[1]] : [0, 0];
  const moved = ([x, y]: Vec2): Vec2 => [x + dx, y + dy];

  const entities: SketchEntity[] = [];
  const add = (geometry: SketchGeometry): EntityId => {
    const id = newId();
    entities.push({ id, construction: construction && geometry.type !== "point", geometry });
    return id;
  };
  const point = (at: Vec2) => add({ type: "point", at: moved(scaled(at)) });
  const corners = file.outline.map(point);
  corners.forEach((start, index) => add({ type: "line", start, end: corners[(index + 1) % corners.length]! }));
  for (const hole of file.holes) add({ type: "circle", center: point(hole.center), radius: hole.radius * scale });

  const { joined, left_out } = file;
  return { entities, corners: [moved(low), moved(high)], unit: used, names_unit: file.unit !== null, joined, left_out };
}
