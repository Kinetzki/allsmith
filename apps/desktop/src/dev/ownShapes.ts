import type { AddedShape, FootprintId, ShapePlace } from "../shared/contract";
import { boardsWith } from "./electronics";
import type { FakeBackend } from "./fakeBackend";
import { find } from "./lists";
import { refusal } from "./refusal";

const MOST = 10;
const AS_DRAWN: ShapePlace = { offset: [0, 0, 0], rotation: [0, 0, 0], scale: [1, 1, 1] };

/** Puts the 3D shapes of files on footprints, roughly as the app does. It reads none of them. */
export class FakeShapes {
  /** What the user picks in the dialog for STEP files. Nothing when they cancel it. */
  file: string | null = null;

  constructor(private readonly session: FakeBackend) {}

  add(id: FootprintId): AddedShape | null {
    const { file } = this;
    if (file === null) return null;
    const { models } = find(this.session.project.footprints, id);
    if (models.length === MOST) throw refusal("LIMIT_REACHED", `there can be at most ${MOST} 3D shapes on a footprint`);
    const origin = { type: "file", source: "", license: "" } as const;
    const outcome = this.session.changeWith("user", "Add 3D shape", (project) => {
      find(project.footprints, id).models.push({ file, copy: `${file}.step`, origin, ...AS_DRAWN });
      return [{ type: "footprint", id }, ...boardsWith(project, id)];
    });
    return { outcome, index: models.length, places: [AS_DRAWN] };
  }
}
