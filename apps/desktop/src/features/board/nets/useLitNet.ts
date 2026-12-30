import { useEffect, useMemo } from "react";

import { backend } from "../../../shared/ipc/backend";
import { keepItems, useItemSelection } from "../../../shared/state/itemSelection";
import { useSession } from "../../../shared/state/session";
import { useReply } from "../../../shared/state/useReply";
import { tellOverBoard } from "../changes";
import { editor } from "../editor";
import { copperOfNet, netAmong, netItem, openLinesOf } from "../model/nets";
import { type OpenBoard, requestFor } from "../model/open";
import { padNames } from "../model/standing";

/** What the picture has of the net that is selected, so that it can light up. Nothing when no net is selected. */
export function useLitNet(open: OpenBoard): string[] | undefined {
  const { project, board } = open;
  const net = useItemSelection(({ selected }) => netAmong(selected));
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  const question = net === undefined ? undefined : `${revision} ${board.id}`;
  const reply = useReply(question, async () => {
    const pads = padNames(project, board);
    const nets = await backend.query.nets(requestFor(open), pads);
    return pads.map((pad, index) => ({ pad, net: nets[index] }));
  });
  const lit = useMemo(() => {
    if (net === undefined) return undefined;
    const pads = reply?.value?.flatMap((one) => (one.net === net ? one.pad : []));
    return [...copperOfNet(board, net), ...(pads ?? [])];
  }, [board, net, reply]);

  const isGone = lit?.length === 0 && reply?.value !== undefined && reply.question === question;
  useEffect(() => {
    if (net === undefined || !isGone) return;
    keepItems((item) => item !== netItem(net));
    editor.set({ note: `Nothing on this board belongs to the net ${net}.` });
  }, [net, isGone]);
  const failure = question === undefined ? undefined : reply?.failure;
  useEffect(() => {
    if (failure) tellOverBoard(board.id, failure);
  }, [failure]);

  return useMemo(() => (net === undefined || !lit ? undefined : [openLinesOf(net), ...lit]), [net, lit]);
}
