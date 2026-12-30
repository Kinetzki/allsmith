import type { Axis, ChangeOutcome, ComponentModel, FootprintId, PlacedShape, ShapePlace } from "../shared/contract";
import { boardsWith } from "./electronics";
import type { FakeBackend } from "./fakeBackend";
import { find } from "./lists";
import { shapeOf } from "./partEdits";
import { refusal } from "./refusal";

const MOST = 10;
const AS_DRAWN: ShapePlace = { offset: [0, 0, 0], rotation: [0, 0, 0], scale: [1, 1, 1] };
/** Where the 3D shape of a file could stand, the better places first. */
const PLACES = [0, 180, 90].map((turn): ShapePlace => ({ ...AS_DRAWN, rotation: [0, 0, turn] }));
const AXES: Axis[] = ["x", "y", "z"];

/** Puts the 3D shapes of files on footprints, roughly as the app does. It reads none of them. */
export class FakeShapes {
  /** What the user picks in the dialog for STEP files. Nothing when they cancel it. */
  file: string | null = null;

  constructor(private readonly session: FakeBackend) {}

  add(id: FootprintId): PlacedShape | null {
    const { file } = this;
    if (file === null) return null;
    const index = find(this.session.project.footprints, id).models.length;
    if (index === MOST) throw refusal("LIMIT_REACHED", `there can be at most ${MOST} 3D shapes on a footprint`);
    const origin = { type: "file", source: "", license: "" } as const;
    const outcome = this.change(id, "Add 3D shape", (models) =>
      models.push({ file, copy: `${file}.step`, origin, ...structuredClone(AS_DRAWN) }),
    );
    return { outcome, index, places: PLACES };
  }

  /** By a quarter about an axis. Without one the shape goes on to its next place, and from the last to the first. */
  turn(id: FootprintId, index: number, about: Axis | null): PlacedShape {
    const { offset, rotation, scale } = shapeOf(find(this.session.project.footprints, id), index);
    const now = PLACES.findIndex((place) => place.rotation.join() === rotation.join());
    const axis = about ? AXES.indexOf(about) : -1;
    // KiCad counts clockwise.
    const turned = rotation.map((angle, number) => (number === axis ? (angle + 270) % 360 : angle));
    const places = about
      ? [{ offset, rotation: turned as ShapePlace["rotation"], scale }]
      : placesAfter(now + 1).map((place) => ({ ...place, scale }));
    const outcome = this.change(id, about ? "Turn 3D shape" : "Move 3D shape", (models) =>
      Object.assign(models[index] ?? {}, places[0]),
    );
    return { outcome, index, places };
  }

  private change(id: FootprintId, label: string, correct: (models: ComponentModel[]) => void): ChangeOutcome {
    return this.session.changeWith("user", label, (project) => {
      correct(find(project.footprints, id).models);
      return [{ type: "footprint", id }, ...boardsWith(project, id)];
    });
  }
}

/** All of them, beginning with this one. */
const placesAfter = (first: number): ShapePlace[] => {
  const start = first % PLACES.length;
  return structuredClone([...PLACES.slice(start), ...PLACES.slice(0, start)]);
};
