import { type KeyboardEvent, useState } from "react";

import type { CheckedItem, Problem } from "../../../shared/contract";
import { LONGEST_TEXT } from "../../../shared/model/limits";
import { acceptProblem, takeBackAccepted } from "../../../shared/state/session";
import { useRoutedBoard } from "../../../shared/state/routing";
import { Button, ErrorNote, LockedWhen, TextInput, useAction } from "../../../shared/ui";

interface AcceptanceProps {
  item: CheckedItem;
  problem: Problem;
}

/** Lets the user live with a problem. The form stays while they look at something else for their note. */
export function Acceptable({ isOffered, ...accepted }: AcceptanceProps & { isOffered: boolean }) {
  const [isOpen, setOpen] = useState(false);
  const isLocked = useRoutedBoard(accepted.item) !== undefined;
  if (!isOpen && !isOffered) return null;
  return (
    <LockedWhen isLocked={isLocked}>
      {isOpen ? (
        <AcceptForm {...accepted} onCancel={() => setOpen(false)} />
      ) : (
        <div className="pn-problem-more">
          <Button onClick={() => setOpen(true)}>Accept…</Button>
        </div>
      )}
    </LockedWhen>
  );
}

/** Goes away together with its row, as soon as the app lists the problem among the accepted ones. */
function AcceptForm({ item, problem, onCancel }: AcceptanceProps & { onCancel(): void }) {
  const [note, setNote] = useState("");
  const [hasTried, setTried] = useState(false);
  const { busy, failure, run } = useAction();
  const reason = note.trim();
  const accept = () => {
    setTried(true);
    // A disabled button would lose the focus.
    if (reason && !busy) void run(() => acceptProblem(item, problem, reason));
  };
  const closeOnEscape = (event: KeyboardEvent) => {
    if (event.key !== "Escape") return;
    event.stopPropagation();
    onCancel();
  };
  return (
    <form
      className="pn-problem-more pn-accept"
      onKeyDown={closeOnEscape}
      onSubmit={(event) => {
        event.preventDefault();
        accept();
      }}
    >
      <TextInput
        label="Note"
        value={note}
        onChange={setNote}
        autoFocus
        maxLength={LONGEST_TEXT}
        error={hasTried && !reason ? "Enter a note." : undefined}
        hint="The problem no longer counts until one of its items changes."
      />
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
      <div className="pn-buttons">
        <Button type="submit" variant="primary">
          Accept
        </Button>
        <Button onClick={onCancel}>Cancel</Button>
      </div>
    </form>
  );
}

/** Why the user lives with a problem, until they no longer want to. */
export function Accepted({ item, problem }: AcceptanceProps) {
  const { busy, failure, run } = useAction();
  const isLocked = useRoutedBoard(item) !== undefined;
  const takeBack = () => {
    if (!busy) void run(() => takeBackAccepted(item, problem));
  };
  return (
    <div className="pn-problem-more">
      <p className="pn-problem-note">{problem.note}</p>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
      <Button disabled={isLocked} onClick={takeBack}>
        Take back
      </Button>
    </div>
  );
}
