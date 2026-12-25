import { commonTo } from "../../../shared/model/commonTo";
import { AngleProperty, CheckProperty, LengthProperty, type Option, SelectProperty } from "../../../shared/ui";
import type { Side } from "../../../shared/contract";
import { correct } from "../corrections";
import type { OpenBoard } from "../model/open";
import { footingsOf, type Stance, standEdits, type Standings, turnedOnto } from "../model/stands";
import { CaptionFields } from "./CaptionFields";

const SIDES: Option<Side>[] = [
  { value: "front", label: "Front" },
  { value: "back", label: "Back" },
];

/** How footprints stand on the board. Several are turned and flipped where each of them lies. */
export function StandFields({ open, standings }: { open: OpenBoard; standings: Standings }) {
  const { units } = open.project;
  const stances: Stance[] = footingsOf(standings);
  const [first, ...others] = stances;
  const change = (wanted: (stance: Stance) => Partial<Stance>, label: string) =>
    correct(open.board.id, standEdits(standings, wanted), label);
  if (!first) return null;
  const [x, y] = first.at;
  return (
    <>
      {others.length === 0 && (
        <>
          <LengthProperty label="X" units={units} value={x} send={(next) => change(() => ({ at: [next, y] }), "Move")} />
          <LengthProperty label="Y" units={units} value={y} send={(next) => change(() => ({ at: [x, next] }), "Move")} />
        </>
      )}
      <AngleProperty
        label="Angle"
        value={commonTo(stances.map(({ angle }) => angle))}
        send={(angle) => change(() => ({ angle }), "Turn")}
      />
      <SelectProperty
        label="Side"
        value={commonTo(stances.map(({ side }) => side))}
        options={SIDES}
        send={(side) => change(turnedOnto(side), "Flip")}
      />
      <CheckProperty
        label="Locked"
        value={commonTo(stances.map(({ locked }) => locked))}
        send={(locked) => change(() => ({ locked }), locked ? "Lock" : "Unlock")}
      />
      <CaptionFields open={open} standings={standings} />
    </>
  );
}
