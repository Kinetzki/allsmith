import type { BoxedComponent, DisplayUnits, Footprint } from "../contract";
import { fieldReason, toFailure } from "../ipc/failure";
import { apply, onOtherProject } from "../state/session";
import { createStore, useStore } from "../state/store";
import { formatLengthWithUnit } from "../units/length";

export type MadeUpHeight = Pick<BoxedComponent, "is_loading" | "is_height_known" | "usual_height" | "is_similar">;

interface HeightsState {
  /** Why something was refused whose field was gone by then, because something else was selected right after. */
  lostRefusal: string | null;
}

const store = createStore<HeightsState>({ lostRefusal: null });

export const forgetLostRefusal = () => store.set({ lostRefusal: null });
export const keepLostRefusal = (lostRefusal: string) => store.set({ lostRefusal });
export const useLostRefusal = (): string | null => useStore(store, ({ lostRefusal }) => lostRefusal);

/** Nothing for a height that somebody has entered, because its field shows it, or that its 3D shape will soon show. */
export function madeUpHeight(
  { is_loading, is_height_known, usual_height, is_similar }: MadeUpHeight,
  units: DisplayUnits,
): string | null {
  if (is_loading || is_height_known) return null;
  if (usual_height === null) return "allsmith does not know how high this kind usually is.";
  const height = formatLengthWithUnit(usual_height, units);
  return is_similar ? `The similar part is ${height} high.` : `Its height is about ${height}, usual for this kind.`;
}

/** The height belongs to the footprint, so it holds for all components with it. Nothing means that nobody knows it. */
export async function setHeight(
  { id, name }: Footprint,
  height: number | null,
  isFieldThere: () => boolean,
): Promise<string | undefined> {
  forgetLostRefusal();
  try {
    await apply([{ type: "edit_footprint", footprint: id, edits: [{ type: "set_height", height }] }], `Set the height of ${name}`);
  } catch (cause) {
    const reason = fieldReason(toFailure(cause));
    if (isFieldThere()) return reason;
    keepLostRefusal(`The height of ${name} stays as it was. ${reason}`);
  }
  return undefined;
}

onOtherProject(forgetLostRefusal);
