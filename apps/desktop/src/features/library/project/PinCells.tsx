import type { MouseEvent } from "react";

import type { CircuitSymbol, Pin, PinKind, PinRow, SymbolEdit } from "../../../shared/contract";
import { LONGEST_NAME } from "../../../shared/model/limits";
import { Button, type Option, SelectProperty, type Send, TextProperty } from "../../../shared/ui";
import type { CorrectSymbol } from "./corrections";
import { type PinLine, pinRowOf } from "./rows";

const KINDS: Record<PinKind, string> = {
  input: "Input",
  output: "Output",
  bidirectional: "Bidirectional",
  tri_state: "Tri-state",
  passive: "Passive",
  free: "Free",
  unspecified: "Unspecified",
  power_input: "Power input",
  power_output: "Power output",
  open_collector: "Open collector",
  open_emitter: "Open emitter",
  not_connected: "Not connected",
};
const OPTIONS = Object.entries(KINDS).map(([value, label]) => ({ value, label }) as Option<PinKind>);

interface PinCellsProps {
  line: PinLine;
  /** All of the symbol. */
  lines: PinLine[];
  correct: CorrectSymbol;
}

export function PinCells({ line: { name, pin, at }, lines, correct }: PinCellsProps) {
  const set = (change: Partial<PinRow>) =>
    correct((latest) => {
      const now = pinAt(latest, at);
      return now ? [edited(now, change)] : [];
    }, "Correct pin");

  /** Both in one step, because no two pins can have the same number in between. */
  const swap: Send<string> = (number) =>
    correct((latest) => {
      const [now, other] = [pinAt(latest, at), latest.units.flatMap(({ pins }) => pins).find((one) => one.number === number)];
      return now && other ? [edited(now, { number }), edited(other, { number: now.number })] : [];
    }, "Swap pins");

  const isTaken = (number: string) => number !== pin.number && lines.some((line) => line.number === number);

  return (
    <>
      <td>
        <TextProperty
          label={`Number of ${name}`}
          value={pin.number}
          maxLength={LONGEST_NAME}
          send={(number) => set({ number })}
          remedy={({ value, retry }) =>
            isTaken(value) && (
              <Button
                onClick={(event) => {
                  focusField(event);
                  retry(swap);
                }}
              >
                Swap with pin {value}
              </Button>
            )
          }
        />
      </td>
      <td>
        <TextProperty label={`Name of ${name}`} value={pin.name} maxLength={LONGEST_NAME} send={(next) => set({ name: next })} />
      </td>
      <td>
        <SelectProperty label={`Kind of ${name}`} value={pin.kind} options={OPTIONS} send={(kind) => set({ kind })} />
      </td>
    </>
  );
}

const pinAt = ({ units }: CircuitSymbol, [unit, place]: PinLine["at"]): Pin | undefined => units[unit]?.pins[place];

const edited = (pin: Pin, change: Partial<PinRow>): SymbolEdit => ({
  type: "set_pin",
  number: pin.number,
  pin: { ...pinRowOf(pin), ...change },
});

/** The button is about to go away, and with it the focus. */
const focusField = ({ currentTarget }: MouseEvent) => currentTarget.closest("td")?.querySelector("input")?.focus();
