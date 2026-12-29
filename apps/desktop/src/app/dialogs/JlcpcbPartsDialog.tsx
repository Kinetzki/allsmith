import { useState } from "react";

import type { JlcpcbKind, JlcpcbPart } from "../../shared/contract";
import { compareNames } from "../../shared/flat/listing";
import { backend } from "../../shared/ipc/backend";
import { commonTo } from "../../shared/model/commonTo";
import { useSession } from "../../shared/state/session";
import { useReply } from "../../shared/state/useReply";
import { Button, Checkbox, Dialog, ErrorNote, useAction } from "../../shared/ui";
import { namesInWords } from "../../shared/units/count";
import { choosePartsForJlcpcb, type SolderingChoice } from "../partsForJlcpcb";
import { closeQuestion, type Question, shell } from "../shell";

/** An agent can go on working while the list is open, so the list follows the project. */
export function JlcpcbPartsDialog({ question }: { question: Extract<Question, { type: "parts_for_jlcpcb" }> }) {
  const { board, goOn } = question;
  const revision = useSession((state) => state.snapshot?.revision);
  const reply = useReply(String(revision), () => backend.query.jlcpcbKinds(board, true));
  const kinds = reply?.value ?? question.kinds;
  const [choice, setChoice] = useState<SolderingChoice>(new Map());
  const { busy, failure, run } = useAction();

  const isSoldered = ({ item, is_soldered }: JlcpcbPart) => choice.get(item) ?? is_soldered;
  const tick = (parts: JlcpcbPart[], next: boolean) =>
    setChoice((before) => {
      const after = new Map(before);
      for (const { item, is_soldered } of parts) {
        if (is_soldered === next) after.delete(item);
        else after.set(item, next);
      }
      return after;
    });
  const goAhead = async () => {
    await choosePartsForJlcpcb(board, choice);
    // An agent's script can hold the change up for so long that the user has given up meanwhile.
    if (shell.get().question !== question) return;
    closeQuestion();
    void goOn();
  };

  const problem = reply?.failure ?? failure;
  return (
    <Dialog
      title="Which parts should JLCPCB solder?"
      width="medium"
      onCancel={closeQuestion}
      actions={
        <>
          <Button onClick={closeQuestion}>Cancel</Button>
          <Button variant="primary" data-autofocus disabled={busy || !!reply?.failure} onClick={() => void run(goAhead)}>
            Export…
          </Button>
        </>
      }
    >
      <p>Untick what you buy and solder yourself. The project remembers your choice.</p>
      <ul className="ap-kinds">
        {kinds.map((kind) => (
          <Kind
            // The line keeps the focus when somebody changes what it says.
            key={kind.parts[0]?.item}
            kind={kind}
            value={commonTo(kind.parts.map(isSoldered))}
            disabled={busy}
            onChange={(next) => tick(kind.parts, next)}
          />
        ))}
      </ul>
      <Sum parts={kinds.flatMap(({ parts }) => parts)} isSoldered={isSoldered} />
      {problem && <ErrorNote>{problem.message}</ErrorNote>}
    </Dialog>
  );
}

interface KindProps {
  kind: JlcpcbKind;
  /** Nothing when JLCPCB solders some of them and the user the others. */
  value: boolean | undefined;
  disabled: boolean;
  onChange(value: boolean): void;
}

function Kind({ kind, ...tick }: KindProps) {
  const names = kind.parts.map(({ reference }) => reference);
  const label = (
    <>
      <span>{kind.value}</span> <span>{kind.package}</span> <span>{kind.number && `LCSC ${kind.number}`}</span>{" "}
      <span>{namesInWords(names)}</span>
    </>
  );
  return (
    <li title={names.join(", ")}>
      <Checkbox label={label} {...tick} />
    </li>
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
