import { useMemo, useState } from "react";

import type { NetName, SceneRequest } from "../../../shared/contract";
import { compareNames } from "../../../shared/flat/listing";
import { backend } from "../../../shared/ipc/backend";
import { useItemSelection } from "../../../shared/state/itemSelection";
import { useReply } from "../../../shared/state/useReply";
import { withParts } from "../model/handling";
import { netAmong, netsOf } from "../model/nets";
import type { OpenBoard } from "../model/open";

export interface ChosenNets {
  nets: NetName[];
  /** Those of the board that are not among them. */
  others: NetName[];
  /** Resolves to why it cannot be added. */
  add(net: NetName): Promise<string | undefined>;
  remove(net: NetName): void;
}

/** What the user changed about the nets of a selection. With another selection, only what was typed stays. */
interface Changes {
  typed: NetName[];
  removed: NetName[];
  selection: string;
}

export function useChosenNets({ project, board, view }: OpenBoard, isWanted: boolean): ChosenNets {
  const selected = useItemSelection((state) => state.selected);
  const [changes, setChanges] = useState<Changes>({ typed: [], removed: [], selection: "" });
  const known = useMemo(() => netsOf(project, board), [project, board]);
  const copper = withParts(project, board, selected).filter((item) => /^(pad|track|via|area):/.test(item));
  const question = isWanted && copper.length > 0 ? JSON.stringify(copper) : undefined;
  const reply = useReply(question, (items) => {
    const request: SceneRequest = { type: "board", board: board.id, view };
    return backend.query.nets(request, JSON.parse(items) as string[]);
  });

  const selection = selected.join(" ");
  const removed = changes.selection === selection ? changes.removed : [];
  const found = [netAmong(selected), ...(question === reply?.question ? (reply?.value ?? []) : [])].flatMap(
    (net) => net ?? [],
  );
  const nets = [...new Set([...found.filter((net) => !removed.includes(net)), ...changes.typed])].toSorted(compareNames);
  return {
    nets,
    others: known.filter((net) => !nets.includes(net)),
    add: async (net) => {
      if (!net) return undefined;
      if (!known.includes(net)) return `This board has no net called ${net}.`;
      setChanges(({ typed }) => ({
        typed: [...typed, net],
        removed: removed.filter((other) => other !== net),
        selection,
      }));
      return undefined;
    },
    remove: (net) =>
      setChanges(({ typed }) => ({
        typed: typed.filter((other) => other !== net),
        removed: [...removed, net],
        selection,
      })),
  };
}
