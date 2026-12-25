import type { LeftOut } from "../../shared/contract";
import { usePartRequest } from "../../shared/state/partRequest";
import { LibraryDialog } from "./LibraryDialog";

/** Opens whenever a part of the library is asked for. `onLeftOut` hears what an imported file lost on the way. */
export function LibraryWindow({ onLeftOut }: { onLeftOut(leftOut: LeftOut[]): void }) {
  const request = usePartRequest();
  return request ? <LibraryDialog key={request.id} {...request} onLeftOut={onLeftOut} /> : null;
}
