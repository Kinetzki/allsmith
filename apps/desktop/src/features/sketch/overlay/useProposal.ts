import type { SketchPreview } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import type { Failure } from "../../../shared/ipc/failure";
import { useSession } from "../../../shared/state/session";
import { useReplyInTurn } from "../../../shared/state/useReply";
import type { Wish } from "../model/wishes";
import type { OpenSketch } from "../useSketch";

/** What the app would make of a wish, or why it would refuse it. */
export function useProposal(
  { part, feature }: OpenSketch,
  wish: Wish | undefined,
): { preview?: SketchPreview | undefined; refusal?: Failure | undefined } {
  // The same wish can have another answer once the sketch has changed.
  const revision = useSession((state) => state.snapshot?.revision);
  const reply = useReplyInTurn(wish && { wish, revision }, ({ wish }) => backend.tools.previewInSketch(part, feature, wish));
  // An answer to where the pointer was before stays until the next one is there, so that the picture does not flicker.
  if (reply?.question.wish.type !== wish?.type || reply?.question.revision !== revision) return {};
  return { preview: reply?.value, refusal: reply?.failure };
}
