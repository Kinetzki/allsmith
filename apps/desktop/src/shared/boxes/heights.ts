import type { Footprint } from "../contract";
import { fieldReason, toFailure } from "../ipc/failure";
import { apply, onOtherProject } from "../state/session";
import { createStore, useStore } from "../state/store";

interface HeightsState {
  /** Why a height was refused whose field was gone by then, because something else was selected right after. */
  lostRefusal: string | null;
}

const store = createStore<HeightsState>({ lostRefusal: null });

export const forgetLostRefusal = () => store.set({ lostRefusal: null });
export const useLostRefusal = (): string | null => useStore(store, ({ lostRefusal }) => lostRefusal);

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
    store.set({ lostRefusal: `The height of ${name} stays as it was. ${reason}` });
  }
  return undefined;
}

onOtherProject(forgetLostRefusal);
