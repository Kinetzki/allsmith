import type { JlcpcbKind, JlcpcbPart } from "../../shared/contract";
import { compareNames } from "../../shared/flat/listing";
import { backend } from "../../shared/ipc/backend";
import { commonTo } from "../../shared/model/commonTo";
import { useSession } from "../../shared/state/session";
import { useReply } from "../../shared/state/useReply";
import { Button, Checkbox, Dialog, ErrorNote } from "../../shared/ui";
import { namesInWords } from "../../shared/units/count";
import { choosePartsForJlcpcb } from "../partsForJlcpcb";
import { closeQuestion, type Question } from "../shell";
import { useTicks } from "./useTicks";

/** An agent can go on working while the list is open, so the list follows the project. */
export function JlcpcbPartsDialog({ question }: { question: Extract<Question, { type: "parts_for_jlcpcb" }> }) {
  const { board } = question;
  const revision = useSession((state) => state.snapshot?.revision);
  const reply = useReply(String(revision), () => backend.query.jlcpcbKinds(board, true));
  const kinds = reply?.value ?? question.kinds;
  const { ticks, tick, goOn, busy, failure } = useTicks(question);

  const isSoldered = ({ item, is_soldered }: JlcpcbPart) => ticks.get(item) ?? is_soldered;
  const goAhead = () => goOn((choice) => choosePartsForJlcpcb(board, choice), question.goOn);

  const problem = reply?.failure ?? failure;
  return (
    <Dialog
      title="Which parts should JLCPCB solder?"
      width="medium"
      onCancel={closeQuestion}
      actions={
        <>
          <Button onClick={closeQuestion}>Cancel</Button>
          <Button variant="primary" data-autofocus disabled={busy || !!reply?.failure} onClick={goAhead}>
            Export…
          </Button>
        </>
      }
    >
      <p>Untick what you buy and solder yourself. The project remembers your choice.</p>
      <ul className="ap-ticks">
        {kinds.map((kind) => (
          <Kind
            // The line keeps the focus when somebody changes what it says.
            key={kind.parts[0]?.item}
            kind={kind}
            value={commonTo(kind.parts.map(isSoldered))}
            disabled={busy}
            onChange={(next) => tick(kind.parts.map(({ item, is_soldered }) => [item, is_soldered]), next)}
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
      <span className="ap-names">{namesInWords(names)}</span>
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
