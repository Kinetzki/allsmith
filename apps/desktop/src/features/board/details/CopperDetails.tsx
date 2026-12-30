import type { Track, Via } from "../../../shared/contract";
import { commonTo } from "../../../shared/model/commonTo";
import { type Fact, Facts, LengthProperty, SelectProperty } from "../../../shared/ui";
import { LineButton } from "../copper/CopperButtons";
import { correct } from "../corrections";
import { RINGS } from "../model/details";
import type { OpenBoard } from "../model/open";
import { NetButton } from "../nets/NetButton";
import { NetProperty } from "./NetProperty";

interface CopperDetailsProps {
  open: OpenBoard;
  tracks: Track[];
  vias: Via[];
  /** What else there is to say about a single one. */
  facts?: Fact[];
}

/** One or several tracks and vias. To change them is to lay them anew, which can be refused (A183). */
export function CopperDetails({ open, tracks, vias, facts }: CopperDetailsProps) {
  const { units } = open.project;
  const net = commonTo([...tracks, ...vias].map((piece) => piece.net));
  const lay = (changed: { tracks?: Track[]; vias?: Via[] }, label: string) =>
    correct(open.board.id, [{ type: "lay", tracks: [], vias: [], ...changed }], label);
  const setVias = (changed: Partial<Via>, label = "Change via size") => lay({ vias: withChange(vias, changed) }, label);
  return (
    <div className="fl-form">
      {tracks.length > 0 && (
        <LengthProperty
          label="Width"
          units={units}
          value={commonTo(tracks.map(({ width }) => width))}
          send={(width) => lay({ tracks: withChange(tracks, { width }) }, "Change track width")}
        />
      )}
      {vias.length > 0 && (
        <>
          <LengthProperty
            label="Diameter"
            units={units}
            value={commonTo(vias.map(({ diameter }) => diameter))}
            send={(diameter) => setVias({ diameter })}
          />
          <LengthProperty
            label="Hole"
            units={units}
            value={commonTo(vias.map(({ hole }) => hole))}
            send={(hole) => setVias({ hole })}
          />
          <SelectProperty
            label="Rings"
            value={commonTo(vias.map(({ rings }) => rings))}
            options={RINGS}
            hint="Where a via has none, other nets may come nearer to it."
            send={(rings) => setVias({ rings }, "Change via rings")}
          />
        </>
      )}
      <NetProperty
        open={open}
        value={net}
        send={(next) => lay({ tracks: withChange(tracks, { net: next }), vias: withChange(vias, { net: next }) }, "Change net")}
      />
      {facts && <Facts facts={facts} />}
      <NetButton net={net} />
      {tracks.length > 0 && <LineButton open={open} tracks={tracks} />}
    </div>
  );
}

/** Without those that have it already, because the app would check whether they may stay. */
const withChange = <T extends object>(items: T[], changed: Partial<T>): T[] =>
  items
    .filter((item) => Object.entries(changed).some(([name, value]) => item[name as keyof T] !== value))
    .map((item) => ({ ...item, ...changed }));
