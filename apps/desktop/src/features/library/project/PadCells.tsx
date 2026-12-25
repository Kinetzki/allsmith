import type { DisplayUnits, PadRow } from "../../../shared/contract";
import { LONGEST_NAME } from "../../../shared/model/limits";
import { AngleProperty, LengthProperty, TextProperty } from "../../../shared/ui";
import type { CorrectFootprint } from "./corrections";
import { type PadLine, padRowOf } from "./rows";
import { holeText, readHole } from "./typed";

interface PadCellsProps {
  line: PadLine;
  units: DisplayUnits;
  correct: CorrectFootprint;
}

type Place = 0 | 1;

export function PadCells({ line: { name, pad, index }, units, correct }: PadCellsProps) {
  const { number, at, size, angle, hole } = padRowOf(pad);
  const set = (change: (now: PadRow) => Partial<PadRow>) =>
    correct(({ pads }) => {
      const now = pads[index] && padRowOf(pads[index]);
      return now ? [{ type: "set_pad", index, pad: { ...now, ...change(now) } }] : [];
    }, "Correct pad");

  const length = (label: string, of: "at" | "size", place: Place) => (
    <td>
      <LengthProperty
        label={`${label} of ${name}`}
        value={{ at, size }[of][place]}
        units={units}
        send={(value) => set((now) => ({ [of]: place === 0 ? [value, now[of][1]] : [now[of][0], value] }))}
      />
    </td>
  );

  const setHole = async (text: string) => {
    const read = readHole(text, units);
    return read.ok ? set(() => ({ hole: read.value })) : read.reason;
  };

  return (
    <>
      <td>
        <TextProperty
          label={`Number of ${name}`}
          value={number}
          maxLength={LONGEST_NAME}
          send={(next) => set(() => ({ number: next }))}
        />
      </td>
      {length("X", "at", 0)}
      {length("Y", "at", 1)}
      {length("Width", "size", 0)}
      {length("Height", "size", 1)}
      <td>
        <AngleProperty label={`Angle of ${name}`} value={angle} send={(next) => set(() => ({ angle: next }))} />
      </td>
      <td>
        <TextProperty label={`Hole of ${name}`} value={holeText(hole, units)} send={setHole} />
      </td>
    </>
  );
}
