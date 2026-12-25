import { useMemo } from "react";

import { LONGEST_NAME } from "../../shared/model/limits";
import { Button, Select, TextInput } from "../../shared/ui";
import { closeArea } from "./areas";
import { editor } from "./editor";
import { presentOutline } from "./followed";
import { aroundBoard } from "./model/areas";
import { netsOf } from "./model/nets";
import type { OpenBoard } from "./model/open";
import type { AreaUse, DrawingArea } from "./tools/area";

const USES: { value: AreaUse; label: string }[] = [
  { value: "copper", label: "Copper" },
  { value: "keepout", label: "Keep out" },
];

/** What the next area is for, and a way to cover the whole board at once. */
export function AreaOptions({ open, doing }: { open: OpenBoard; doing: DrawingArea }) {
  const { project, board } = open;
  const nets = useMemo(() => netsOf(project, board), [project, board]);
  const all = useMemo(() => aroundBoard(project, { ...board, outline: presentOutline(board) }), [project, board]);
  const change = (changed: Partial<DrawingArea>) =>
    editor.set({ tool: { type: "area", doing: { ...doing, ...changed } }, note: undefined });
  const isCopper = doing.use === "copper";
  const net = doing.net || (doing.found?.name ?? "");
  return (
    <div className="bd-options">
      <Select label="Use" value={doing.use} options={USES} onChange={(use) => change({ use })} />
      {isCopper && (
        <TextInput
          label="Net"
          value={net}
          onChange={(typed) => change({ net: typed, found: undefined })}
          suggestions={nets}
          maxLength={LONGEST_NAME}
        />
      )}
      <Button
        disabled={!all || (isCopper && !net.trim())}
        title={isCopper && !net ? "Choose a net first" : undefined}
        onClick={() => all && void closeArea(open, doing, all)}
      >
        Whole board
      </Button>
    </div>
  );
}
