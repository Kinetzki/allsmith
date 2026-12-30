import { type KeyboardEvent, useMemo, useState } from "react";

import { Icon } from "../../../shared/icons/Icon";
import { isRouting } from "../../../shared/model/routing";
import { startRouting, useRouting } from "../../../shared/state/routing";
import { useProblems } from "../../../shared/state/useProblems";
import { Button, ErrorNote, oncePerDoubleClick, Select, useAction } from "../../../shared/ui";
import { namesInWords } from "../../../shared/units/count";
import { unplacedOn } from "../model/components";
import type { OpenBoard } from "../model/open";
import { work } from "../work/work";
import { NetChoice } from "./NetChoice";
import { closeRoute } from "./stage";
import { useChosenNets } from "./useChosenNets";

/** KiCad's name for the rule that a connection without a track breaks. */
const OPEN_CONNECTION = "unconnected_items";
/** The app lists no more problems of a kind, so with as many as this there can be others. */
const MOST_LISTED = 500;

type Scope = "all" | "nets";

/** What the router is to do on the open board. */
export function RouterForm({ open }: { open: OpenBoard }) {
  const { project, board } = open;
  const [scope, setScope] = useState<Scope>("all");
  const { found } = useProblems({ type: "board", id: board.id }, true);
  const amount = found?.problems.filter(({ rule }) => rule === OPEN_CONNECTION).length;
  const chosen = useChosenNets(open, scope === "nets");
  const unplaced = useMemo(() => unplacedOn(project, board).map(({ reference }) => reference), [project, board]);
  const other = useRouting(({ report }) => (isRouting(report) ? report.board : undefined));
  const { busy, failure, run } = useAction();

  const isDone = scope === "all" && amount === 0 && found?.is_settled === true;
  const hasNothing = isDone || (scope === "nets" && chosen.nets.length === 0);
  const start = async () => {
    if (await run(() => startRouting(board.id, scope === "all" ? null : chosen.nets))) closeRoute();
  };
  const cleanUp = () => void run(() => work(open, { type: "clean_up", nets: [] }));
  const closeOnEscape = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    event.preventDefault();
    closeRoute();
  };

  return (
    <section className="bd-options bd-router" aria-label="Router" onKeyDown={closeOnEscape}>
      <Select<Scope>
        label="Route"
        value={scope}
        options={[
          { value: "all", label: `All open connections${inBrackets(amount)}` },
          { value: "nets", label: "Selected nets" },
        ]}
        onChange={setScope}
      />
      {scope === "nets" && <NetChoice {...chosen} />}
      {isDone && <p>Every connection is made.</p>}
      {unplaced.length > 0 && (
        <p className="bd-warning" title={unplaced.join(", ")}>
          <Icon name="warning" size={14} />
          {namesInWords(unplaced)} {unplaced.length === 1 ? "has" : "have"} no place yet. The router leaves{" "}
          {unplaced.length === 1 ? "it" : "them"} out.
        </p>
      )}
      {other && <p>The router is still working on {nameOf(project.boards, other)}. It does one board at a time.</p>}
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
      <div className="bd-choices">
        <Button variant="primary" disabled={busy || hasNothing || other !== undefined} onClick={() => void start()}>
          Start
        </Button>
        <Button
          disabled={busy || board.tracks.length + board.vias.length === 0}
          title="Removes doubled tracks, loose ends and vias that join nothing"
          onClick={oncePerDoubleClick(cleanUp)}
        >
          Clean up tracks
        </Button>
        <Button onClick={closeRoute}>Close</Button>
      </div>
    </section>
  );
}

function inBrackets(amount: number | undefined): string {
  if (amount === undefined) return "";
  return amount < MOST_LISTED ? ` (${amount})` : ` (${amount} or more)`;
}

const nameOf = (boards: OpenBoard["project"]["boards"], id: string): string =>
  boards.find((board) => board.id === id)?.name ?? "another board";
