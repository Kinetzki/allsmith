import { Fragment, useState } from "react";

import type { NamedNumber, NumberEdit } from "../../../shared/contract";
import { fieldReason } from "../../../shared/ipc/failure";
import { ErrorNote, IconButton } from "../../../shared/ui";
import { trimmed } from "../../../shared/units/length";
import { Folding, unfold } from "./Folding";
import { NumberForm } from "./NumberForm";
import { Row } from "./Row";
import { useEdits } from "./useEdits";

const NEW = Symbol("new");

/** The numbers with a name. Every number field of a step and every dimension of a sketch can follow them. */
export function Numbers({ numbers }: { numbers: NamedNumber[] }) {
  const [open, setOpen] = useState<string | typeof NEW>();
  const close = () => setOpen(undefined);
  return (
    <Folding
      type="number"
      title="Numbers"
      isOpenAtFirst={numbers.length > 0}
      actions={
        <IconButton
          icon="insert"
          label="New number"
          onClick={() => {
            unfold("number");
            setOpen(NEW);
          }}
        />
      }
    >
      {numbers.length === 0 && open !== NEW && (
        <p className="ui-empty">
          Give a number a name, such as wall for 2. Wherever a step or a sketch needs a number, = wall follows it.
        </p>
      )}
      <ul className="pn-list">
        {numbers.map((number) => {
          const isOpen = open === number.name;
          return (
            <Fragment key={number.name}>
              <NumberRow number={number} isOpen={isOpen} onOpen={() => setOpen(isOpen ? undefined : number.name)} />
              {isOpen && (
                <li>
                  <NumberForm numbers={numbers} number={number} onDone={close} />
                </li>
              )}
            </Fragment>
          );
        })}
        {open === NEW && (
          <li>
            <NumberForm numbers={numbers} onDone={close} />
          </li>
        )}
      </ul>
    </Folding>
  );
}

interface NumberRowProps {
  number: NamedNumber;
  isOpen: boolean;
  onOpen(): void;
}

function NumberRow({ number: { name, formula, note, value }, isOpen, onOpen }: NumberRowProps) {
  const { failure, edit } = useEdits();
  const change = (one: NumberEdit) => edit({ type: "edit_numbers", edits: [one] });
  const isPlain = Number(formula) === value;
  return (
    <Row
      icon="dimension"
      name={name}
      isCurrent={isOpen}
      onSelect={onOpen}
      onRename={(to) => change({ type: "rename", name, to })}
      onDelete={() => change({ type: "delete", name })}
      mark={
        <>
          {!isPlain && (
            <span className="pn-formula" title={formula}>
              = {formula}
            </span>
          )}
          <span className="pn-result">{trimmed(value, 4)}</span>
        </>
      }
      note={failure ? <ErrorNote>{fieldReason(failure)}</ErrorNote> : note}
    />
  );
}
