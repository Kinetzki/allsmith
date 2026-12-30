import { useMemo } from "react";

import type { BoardId, JlcpcbKind, JlcpcbPart } from "../../shared/contract";
import { compareNames } from "../../shared/flat/listing";
import { commonTo } from "../../shared/model/commonTo";
import { useSession } from "../../shared/state/session";
import { Button, Checkbox, Dialog, ErrorNote } from "../../shared/ui";
import { namesInWords } from "../../shared/units/count";
import { choosePartsForJlcpcb, useKindsForJlcpcb } from "../partsForJlcpcb";
import { BesidePreview } from "./BesidePreview";
import { goThroughLines, usePointedLine } from "./usePointedLine";
import { useTicks } from "./useTicks";

interface JlcpcbPartsProps {
  board: BoardId;
  /** Shown until the app has said what they are now. */
  kinds: JlcpcbKind[];
  title: string;
  /** What the button says that keeps the choice. */
  action: string;
  onClose(): void;
  /** Comes after `onClose`, once the project has kept the choice. */
  onKept?(): void;
}

/** An agent can go on working while the list is open, so the list follows the project. */
export function JlcpcbPartsDialog({ board, kinds: first, title, action, onClose, onKept }: JlcpcbPartsProps) {
  const name = useSession((state) => state.snapshot?.project.boards.find(({ id }) => id === board)?.name);
  const reply = useKindsForJlcpcb(board);
  const kinds = reply?.value ?? first;
  const { ticks, tick, goOn, busy, failure } = useTicks();
  const { pointed, pointing } = usePointedLine();
  const shown = kinds.find(({ parts }) => parts.some(({ item }) => item === pointed));
  const lit = useMemo(() => shown?.parts.map(({ item }) => item), [shown]);

  const isSoldered = ({ item, is_soldered }: JlcpcbPart) => ticks.get(item) ?? is_soldered;
  const goAhead = () =>
    goOn(
      (choice) => choosePartsForJlcpcb(board, choice),
      () => {
        onClose();
        onKept?.();
      },
    );

  const problem = reply?.failure ?? failure;
  return (
    <Dialog
      title={title}
      width="widest"
      onCancel={onClose}
      actions={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" data-autofocus disabled={busy || !!reply?.failure} onClick={goAhead}>
            {action}
          </Button>
        </>
      }
    >
      <BesidePreview shown={name === undefined ? undefined : { model: { type: "board", id: board }, name }} lit={lit}>
        <p>Untick what you buy and solder yourself. The project remembers your choice.</p>
        <ul className="ap-ticks" onKeyDown={goThroughLines}>
          {kinds.map((kind) => {
            const line = kind.parts[0]?.item ?? "";
            return (
              // The line keeps the focus when somebody changes what it says.
              <li key={line} title={namesOf(kind).join(", ")} aria-current={kind === shown || undefined} {...pointing(line)}>
                <Checkbox
                  label={<Kind kind={kind} />}
                  value={commonTo(kind.parts.map(isSoldered))}
                  disabled={busy}
                  tabIndex={kind === (shown ?? kinds[0]) ? 0 : -1}
                  onChange={(next) => tick(kind.parts.map(({ item, is_soldered }) => [item, is_soldered]), next)}
                />
              </li>
            );
          })}
        </ul>
        <Sum parts={kinds.flatMap(({ parts }) => parts)} isSoldered={isSoldered} />
        {problem && <ErrorNote>{problem.message}</ErrorNote>}
      </BesidePreview>
    </Dialog>
  );
}

const namesOf = ({ parts }: JlcpcbKind): string[] => parts.map(({ reference }) => reference);

function Kind({ kind }: { kind: JlcpcbKind }) {
  return (
    <>
      <span>{kind.value}</span> <span>{kind.package}</span> <span>{kind.number && `LCSC ${kind.number}`}</span>{" "}
      <span className="ap-names">{namesInWords(namesOf(kind))}</span>
    </>
  );
}

function Sum({ parts, isSoldered }: { parts: JlcpcbPart[]; isSoldered(part: JlcpcbPart): boolean }) {
  const byHand = parts.filter((part) => !isSoldered(part)).map(({ reference }) => reference);
  const names = byHand.toSorted(compareNames);
  return (
    <p aria-live="polite" title={names.join(", ")}>
      JLCPCB solders {parts.length - names.length} of {parts.length} parts.
      {names.length > 0 && ` You buy and solder ${namesInWords(names)} yourself.`}
    </p>
  );
}
