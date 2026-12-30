import { useState } from "react";

import type { Circuit, Component, NewReference, NumberOrder } from "../../shared/contract";
import { useFirstOnes } from "../../shared/flat/useFirstOnes";
import { backend } from "../../shared/ipc/backend";
import { changeDraft, useSession } from "../../shared/state/session";
import { useReply } from "../../shared/state/useReply";
import { Button, Checkbox, Dialog, ErrorNote, Select, Settling, useAction } from "../../shared/ui";
import { countsInWords } from "../../shared/units/count";

const ORDERS: { value: NumberOrder; label: string }[] = [
  { value: "rows", label: "In rows, from left to right" },
  { value: "columns", label: "In columns, from top to bottom" },
];

interface RenumberDialogProps {
  circuit: Circuit;
  /** The components that are selected. */
  selected: Component[];
  onClose(): void;
}

/** Numbers components by where they stand, after showing what each of them will be called (A800). */
export function RenumberDialog({ circuit, selected, onClose }: RenumberDialogProps) {
  const [order, setOrder] = useState<NumberOrder>("rows");
  const [isPartial, setPartial] = useState(false);
  const { busy, failure, run, clear } = useAction();
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  const only = isPartial ? selected.map(({ id }) => id) : null;
  const question = [revision, order, ...(only ?? ["all"])].join(" ");
  const reply = useReply(question, () => backend.query.renumbered(circuit.id, order, only));
  const names = reply?.value;
  const problem = failure ?? reply?.failure;

  const renumber = () =>
    run(async () => {
      await changeDraft(circuit.id, [{ type: "renumber", order, ...(only && { components: only }) }], "Renumber");
      onClose();
    });

  return (
    <Dialog
      title="Renumber components"
      width="medium"
      onCancel={onClose}
      actions={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button
            variant="primary"
            data-autofocus
            disabled={busy || !names?.length || reply?.question !== question}
            onClick={() => void renumber()}
          >
            Renumber
          </Button>
        </>
      }
    >
      <Select
        label="Order"
        value={order}
        options={ORDERS}
        hint={isPartial ? "Page by page. The numbers of all others are left out." : "Page by page, from 1 for each letter."}
        onChange={(next) => {
          setOrder(next);
          clear();
        }}
      />
      {selected.length > 0 && (
        <Checkbox
          label={selected.length === 1 ? "Only the selected one" : `Only the ${selected.length} selected ones`}
          value={isPartial}
          onChange={(next) => {
            setPartial(next);
            clear();
          }}
        />
      )}
      {!reply && <Settling>Looking at the pages…</Settling>}
      {names && <NewNames names={names} />}
      {problem && <ErrorNote>{problem.message}</ErrorNote>}
    </Dialog>
  );
}

function NewNames({ names }: { names: NewReference[] }) {
  const { shown, rest } = useFirstOnes(names, "new names");
  if (names.length === 0) return <p>They are numbered in this order already.</p>;
  return (
    <>
      <p>
        {countsInWords([[names.length, "component"]])} {names.length === 1 ? "gets" : "get"} another name:
      </p>
      <div className="ci-long-list">
        <table className="ui-table" aria-label="New names">
          <thead>
            <tr>
              <th>Now</th>
              <th>New</th>
            </tr>
          </thead>
          <tbody>
            {shown.map(({ component, from, to }) => (
              <tr key={component}>
                <td>{from}</td>
                <td>{to}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {rest}
      <p className="ui-field-hint">Names that are printed on a board change as well.</p>
    </>
  );
}
