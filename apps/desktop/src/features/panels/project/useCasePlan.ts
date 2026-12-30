import { useState } from "react";

import type { BoardId, CaseChoices, CasePlan } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import type { Failure } from "../../../shared/ipc/failure";
import { useSession } from "../../../shared/state/session";
import { useReplyInTurn } from "../../../shared/state/useReply";

interface Proposal {
  /** The latest one that can be made. Nothing until the app has had a look at the board. */
  plan?: CasePlan | undefined;
  /** Why there is none for the choices as they are. */
  refusal?: Failure | undefined;
}

/** What the case would be like. */
export function useCasePlan(board: BoardId, choices: CaseChoices): Proposal {
  // The same choices can have another answer once the project has changed.
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  const reply = useReplyInTurn({ board, choices, revision }, ({ board, choices }) => backend.query.casePlan(board, choices));
  const [latest, setLatest] = useState(reply);
  if (reply?.value && reply !== latest) setLatest(reply);
  if (reply?.question.board !== board) return {};
  return { plan: latest?.question.board === board ? latest.value : undefined, refusal: reply.failure };
}
