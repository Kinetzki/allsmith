import type { BoardFigures, DisplayUnits, NetName, Size } from "../../../shared/contract";
import { useFirstOnes } from "../../../shared/flat/useFirstOnes";
import { ErrorNote, type Fact, Facts, Settling } from "../../../shared/ui";
import { countsInWords } from "../../../shared/units/count";
import { formatArea, formatLength, formatLengthWithUnit } from "../../../shared/units/length";
import { openSettings } from "../editor";
import { turnFlat } from "../look/look";
import type { OpenBoard } from "../model/open";
import { showNet } from "../nets/show";
import { useBoardFigures } from "../nets/useBoardFigures";

/** The board in numbers. They are counted only while somebody looks at them. */
export function FiguresTab({ open: { project, board }, isShown }: { open: OpenBoard; isShown: boolean }) {
  const reply = useBoardFigures(isShown ? board.id : undefined);
  const show = (net: NetName) => {
    openSettings(undefined);
    turnFlat(board.id);
    showNet(net);
  };
  if (reply?.failure) return <ErrorNote>The board could not be measured. {reply.failure.message}</ErrorNote>;
  if (!reply?.value) return <Settling />;
  const { holes, nets, extra_costs: costs } = reply.value;
  return (
    <div className="bd-settings bd-figures">
      <Facts facts={factsOf(reply.value, project.units)} />
      <Holes holes={holes} units={project.units} />
      <fieldset>
        <legend>Extra costs at JLCPCB</legend>
        {costs.reasons.length === 0 && <p>Nothing that allsmith looks for would cost extra.</p>}
        {costs.reasons.map((reason) => (
          <p key={reason}>{reason}</p>
        ))}
        <p className="bd-remark">
          As of {dayOf(costs.as_of)}. {costs.not_judged}
        </p>
      </fieldset>
      <Nets nets={nets} units={project.units} onShow={show} />
    </div>
  );
}

function factsOf({ size, area, copper_layers, components, tracks, vias }: BoardFigures, units: DisplayUnits): Fact[] {
  return [
    ["Size", size ? sizeInWords(size, units) : "None yet"],
    ["Area", area === null ? "None yet" : formatArea(area, units)],
    ["Copper layers", String(copper_layers)],
    ["Components", componentsInWords(components)],
    ["Other footprints", String(components.loose)],
    ["Tracks", tracksInWords(tracks, units)],
    ["Vias", String(vias)],
  ];
}

const sizeInWords = ([width, length]: Size, units: DisplayUnits): string =>
  `${formatLength(width, units)} × ${formatLengthWithUnit(length, units)}`;

function componentsInWords({ front, back, without_place: waiting }: BoardFigures["components"]): string {
  const places: [number, string][] = [
    [front, "on the front"],
    [back, "on the back"],
    [waiting, "without a place"],
  ];
  const there = places.filter(([amount]) => amount > 0).map(([amount, where]) => `${amount} ${where}`);
  return there.join(", ") || "None";
}

function tracksInWords({ count, length, finest }: BoardFigures["tracks"], units: DisplayUnits): string {
  if (finest === null) return "None";
  const [all, least] = [length, finest].map((mm) => formatLengthWithUnit(mm, units));
  return `${countsInWords([[count, "piece"]])}, together ${all}, the finest ${least} wide`;
}

/** The day alone, as the app writes it, is midnight in Greenwich. */
const dayOf = (date: string): string => new Date(date).toLocaleDateString("en", { dateStyle: "long", timeZone: "UTC" });

function Holes({ holes, units }: { holes: BoardFigures["holes"]; units: DisplayUnits }) {
  if (holes.length === 0) return null;
  return (
    <fieldset>
      <legend>Holes</legend>
      <table className="ui-table" aria-label="Holes">
        <thead>
          <tr>
            <th>Size</th>
            <th>Wall</th>
            <th className="ui-number">Holes</th>
          </tr>
        </thead>
        <tbody>
          {holes.map(({ size, is_plated: isPlated, count }) => (
            <tr key={`${size.join(" ")} ${isPlated}`}>
              <td>{size[0] === size[1] ? formatLengthWithUnit(size[0], units) : sizeInWords(size, units)}</td>
              <td>{isPlated ? "Plated" : "Not plated"}</td>
              <td className="ui-number">{count}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </fieldset>
  );
}

interface NetsProps {
  nets: BoardFigures["nets"];
  units: DisplayUnits;
  onShow(net: NetName): void;
}

function Nets({ nets, units, onShow }: NetsProps) {
  const { shown, rest } = useFirstOnes(nets, "nets");
  const hasAreas = nets.some((net) => net.has_areas);
  if (nets.length === 0) return null;
  return (
    <fieldset>
      <legend>Nets</legend>
      <p>Click a net to see all of it on the board.</p>
      <table className="ui-table" aria-label="Nets">
        <thead>
          <tr>
            <th>Net</th>
            <th className="ui-number">Pads</th>
            <th className="ui-number">Vias</th>
            <th className="ui-number">Length</th>
            {hasAreas && <th>Copper areas</th>}
          </tr>
        </thead>
        <tbody>
          {shown.map(({ net, pads, vias, length, has_areas: hasOne }) => (
            <tr key={net}>
              <td>
                <button type="button" onClick={() => onShow(net)}>
                  {net}
                </button>
              </td>
              <td className="ui-number">{pads}</td>
              <td className="ui-number">{vias}</td>
              <td className="ui-number">{formatLengthWithUnit(length, units)}</td>
              {hasAreas && <td>{hasOne ? "Yes" : ""}</td>}
            </tr>
          ))}
        </tbody>
      </table>
      {rest}
      <p className="bd-remark">
        A length is that of the tracks and of the way through the vias. Copper areas are not in it.
      </p>
    </fieldset>
  );
}
