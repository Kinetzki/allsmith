import type { NetName } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { toFailure } from "../../../shared/ipc/failure";
import { itemSelection, type Place, showItems } from "../../../shared/state/itemSelection";
import { tellOverBoard } from "../changes";
import { editor } from "../editor";
import { netItem } from "../model/nets";
import { type OpenBoard, requestFor } from "../model/open";

/** Selects a net. It lights up until something else is selected or nothing any more. */
export const showNet = (net: NetName, sought: Place | "everything" | null = null): void =>
  showItems([netItem(net)], sought);

/** Selects the net of something, as soon as the app has said which one that is. */
export async function showNetOf(open: OpenBoard, item: string): Promise<void> {
  const { selected } = itemSelection.get();
  try {
    const [net] = await backend.query.nets(requestFor(open), [item]);
    if (itemSelection.get().selected !== selected) return;
    if (net) showNet(net);
    else editor.set({ note: "This belongs to no net." });
  } catch (cause) {
    tellOverBoard(open.board.id, toFailure(cause));
  }
}
