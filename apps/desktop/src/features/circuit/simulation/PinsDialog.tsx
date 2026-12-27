import { useState } from "react";

import type { NamedPin, UnmatchedPins } from "../../../shared/contract";
import { compareNames } from "../../../shared/flat/listing";
import type { StatedPins } from "../../../shared/ipc/backend";
import type { Failure } from "../../../shared/ipc/failure";
import { Button, IconButton } from "../../../shared/ui";
import { namesInWords } from "../../../shared/units/count";
import { AskingDialog } from "./AskingDialog";
import { ModelNotes } from "./ModelNotes";

interface PinsDialogProps {
  unmatched: UnmatchedPins;
  action: string;
  failure: Failure | null;
  onGive(pins: StatedPins[]): void;
  onCancel(): void;
}

/** What was said about the pins of one copy of the model. `null` for one that stays open. */
type Said = ReadonlyMap<string, string | null>;

/** Asks which pin of a component is which pin of its simulation model, because a wrong pair would still give curves. */
export function PinsDialog({ unmatched, onGive, ...rest }: PinsDialogProps) {
  const { model, model_pins, component, clear, notes } = unmatched;
  const pins = unmatched.component_pins.toSorted((a, b) => compareNames(a.number, b.number));
  const [copies, setCopies] = useState<Said[]>(() => clear.map((copy) => new Map(Object.entries(copy))));
  const hasSeveral = copies.length > 1;
  const say = (index: number, pin: string, said: string | null | undefined) =>
    setCopies((before) => before.map((copy, place) => (place === index ? withPin(copy, pin, said) : copy)));

  return (
    <AskingDialog
      {...rest}
      title="Which pin is which?"
      width="medium"
      isReady={copies.every((copy) => model_pins.every((pin) => copy.has(pin)))}
      onSubmit={() => onGive(copies.map((copy) => Object.fromEntries(copy)))}
    >
      <p>
        The pins of {component} and of the simulation model {model} do not match by their names.{" "}
        {notes.length > 0 ? "Its file says:" : "Its file or data sheet tells which one is which."}
      </p>
      <ModelNotes notes={notes} />
      <div className="ci-long-list">
        <table className="ui-table ci-pin-pairs" aria-label="Pins">
          <thead>
            <tr>
              <th>Pin of {model}</th>
              {copies.map((_, index) => (
                <th key={index}>
                  {hasSeveral ? `Copy ${index + 1} in ${component}` : `Pin of ${component}`}
                  {hasSeveral && (
                    <IconButton
                      icon="close"
                      label={`Take copy ${index + 1} away`}
                      onClick={() => setCopies((before) => before.filter((_, place) => place !== index))}
                    />
                  )}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {model_pins.map((pin, row) => (
              <tr key={pin}>
                <td>{pin}</td>
                {copies.map((copy, index) => (
                  <td key={index}>
                    <PinSelect
                      label={`Pin ${pin} of ${model}${hasSeveral ? `, copy ${index + 1}` : ""}`}
                      isFirst={row + index === 0}
                      pins={pins}
                      said={copy.get(pin)}
                      onSay={(said) => say(index, pin, said)}
                    />
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <Conspicuous pins={pins} copies={copies} />
      {pins.length > model_pins.length && (
        <div className="ci-another-copy">
          <Button icon="insert" onClick={() => setCopies((before) => [...before, new Map()])}>
            Add a copy
          </Button>
          <span>For a part with equal halves, such as a double op-amp.</span>
        </div>
      )}
    </AskingDialog>
  );
}

function withPin(copy: Said, pin: string, said: string | null | undefined): Said {
  const next = new Map(copy);
  if (said === undefined) next.delete(pin);
  else next.set(pin, said);
  return next;
}

interface PinSelectProps {
  label: string;
  isFirst: boolean;
  pins: NamedPin[];
  /** Nothing as long as nobody has said it. */
  said: string | null | undefined;
  onSay(said: string | null | undefined): void;
}

const UNSAID = "";
const OPEN = "open";
/** So that no number is taken for one of the others. */
const NUMBER = "#";

function PinSelect({ label, isFirst, pins, said, onSay }: PinSelectProps) {
  const value = said === undefined ? UNSAID : said === null ? OPEN : NUMBER + said;
  return (
    <select
      className="ui-text-input"
      aria-label={label}
      data-autofocus={isFirst || undefined}
      value={value}
      onChange={({ currentTarget: { value: next } }) =>
        onSay(next === UNSAID ? undefined : next === OPEN ? null : next.slice(NUMBER.length))
      }
    >
      <option value={UNSAID}>Choose…</option>
      {pins.map((pin) => (
        <option key={pin.number} value={NUMBER + pin.number}>
          {pinName(pin)}
        </option>
      ))}
      <option value={OPEN}>Stays open</option>
    </select>
  );
}

const pinName = ({ number, name }: NamedPin): string => (name ? `${number} ${name}` : number);

/** Says what is allowed but could be a mistake: pins that nobody has chosen, or twice in the same copy. */
function Conspicuous({ pins, copies }: { pins: NamedPin[]; copies: Said[] }) {
  const chosen = copies.map((copy) => [...copy.values()]);
  const isTwice = ({ number }: NamedPin) => chosen.some((copy) => copy.filter((one) => one === number).length > 1);
  const twice = pins.filter(isTwice).map(pinName);
  const unused = pins.filter(({ number }) => !chosen.flat().includes(number)).map(pinName);
  if (twice.length + unused.length === 0) return null;
  return (
    <p className="ui-field-hint">
      {twice.length > 0 && `Chosen twice: ${namesInWords(twice)}. `}
      {unused.length > 0 && `Not chosen: ${namesInWords(unused)}.`}
    </p>
  );
}
