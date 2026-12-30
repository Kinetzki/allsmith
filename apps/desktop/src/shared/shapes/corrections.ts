import type { ComponentModel, FootprintEdit, FootprintId } from "../contract";
import type { Failure } from "../ipc/failure";
import { correctInTurn } from "../state/corrections";
import { session } from "../state/session";

/** A 3D shape of a footprint as the user sees it. */
export interface ShownShape {
  footprint: FootprintId;
  /** Its number among the 3D shapes of the footprint. */
  index: number;
  shape: ComponentModel;
}

/** Made from the shape as the corrections before have left it. */
export type ShapeEdit = (latest: ComponentModel) => FootprintEdit;

/**
 * Corrects a 3D shape, unless somebody has taken it away meanwhile and another one has its number. Resolves to why it was
 * refused.
 */
export const correctShape = (shown: ShownShape, edit: ShapeEdit, label: string): Promise<Failure | undefined> =>
  correctInTurn(() => {
    const { footprint, index, shape } = shown;
    const footprints = session.get().snapshot?.project.footprints ?? [];
    const latest = footprints.find(({ id }) => id === footprint)?.models[index];
    if (!latest || latest.file !== shape.file || latest.copy !== shape.copy) return undefined;
    return { type: "edit_footprint", footprint, edits: [edit(latest)] };
  }, label);
