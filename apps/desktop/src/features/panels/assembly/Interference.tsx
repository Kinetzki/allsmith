import { useCallback } from "react";

import { BoxedList } from "../../../shared/boxes/BoxedList";
import type { Assembly, ComponentName, InstanceId, Interference, InterferenceReport, Project } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { componentIn, nameOnBoard } from "../../../shared/model/boardComponents";
import { whyNoBody } from "../../../shared/model/boxes";
import { instanceName } from "../../../shared/model/lookup";
import { boardAt, instanceIn } from "../../../shared/model/members";
import { createProjectMemory } from "../../../shared/state/projectMemory";
import { isSameThing, selectPair, useSelection } from "../../../shared/state/selection";
import { openDocument } from "../../../shared/state/workspace";
import { Button, OptionalLengthProperty } from "../../../shared/ui";
import { countsInWords } from "../../../shared/units/count";
import { formatLengthWithUnit, formatVolume } from "../../../shared/units/length";
import { CheckPanel } from "./Checks";

const TEXTS = {
  asking: "Checking…",
  again: "Check again",
  outdated: "The assembly has changed since this was checked.",
};

/** In millimetres. The session looks no further either. */
const LARGEST_GAP = 10;

/** What counts as too close in an assembly. Nothing is looked for as long as there is no value. */
const gaps = createProjectMemory<number>();

interface InAssembly {
  project: Project;
  assembly: Assembly;
}

interface Checked {
  report: InterferenceReport;
  gap: number;
}

export function InterferencePanel({ project, assembly }: InAssembly) {
  const { id } = assembly;
  const { units } = project;
  const gap = gaps.useValue(id) ?? 0;
  const ask = useCallback(async () => ({ report: await backend.query.interference(id, gap), gap }), [id, gap]);
  const send = async (wanted: number | null) => {
    const isPossible = wanted === null || (wanted >= 0 && wanted <= LARGEST_GAP);
    if (!isPossible) return `Enter a length up to ${formatLengthWithUnit(LARGEST_GAP, units)}.`;
    gaps.set(id, wanted ?? 0);
    return undefined;
  };
  const setting = (
    <OptionalLengthProperty
      label="Also list parts closer than"
      units={units}
      value={gap === 0 ? null : gap}
      placeholder="Off"
      send={send}
    />
  );
  return (
    <CheckPanel<Checked> title="Interference" texts={TEXTS} setting={setting} ask={ask}>
      {(checked) => <Report project={project} assembly={assembly} {...checked} />}
    </CheckPanel>
  );
}

function Report({ project, assembly, report, gap }: InAssembly & Checked) {
  const { overlaps, too_close, unknown_heights, uncertain_heights, boxes, without_body } = report;
  const inAssembly = { project, assembly };
  const length = (mm: number) => formatLengthWithUnit(mm, project.units);
  const colliding = overlaps.length === 0 ? nothingFound(report) : `${pairsThat(overlaps.length, "overlaps", "overlap")}.`;
  const close = too_close.length === 0 ? "No gaps below" : `${pairsThat(too_close.length, "is", "are")} closer than`;
  return (
    <>
      <p className="ui-empty">{gap === 0 ? colliding : `${colliding} ${close} ${length(gap)}.`}</p>
      {overlaps.length > 0 && (
        <Pairs
          {...inAssembly}
          heads={["Parts", "Overlap"]}
          lines={overlaps.map((overlap) => [overlap, formatVolume(overlap.volume, project.units)])}
        />
      )}
      {too_close.length > 0 && (
        <Pairs
          {...inAssembly}
          heads={["Too close", "Distance"]}
          lines={too_close.map((found) => [found, length(found.distance)])}
        />
      )}
      {boxes.length > 0 && <p className="ui-empty">{`${amountOf(boxes.length)} compared as ${standIns(boxes.length)}`}</p>}
      {unknown_heights.length > 0 && (
        <section aria-label="Not compared">
          <p className="ui-empty">
            {amountOf(unknown_heights.length)} not compared, because nobody has entered how high they are.
          </p>
          <BoxedList project={project} model={{ type: "assembly", id: assembly.id }} boxes={unknown_heights} />
        </section>
      )}
      {uncertain_heights.length > 0 && (
        <section aria-label="Height not certain">
          <p className="ui-empty">
            {amountOf(uncertain_heights.length)} compared with the 3D shape of a similar part. The real one can be higher.
          </p>
          <BoxedList project={project} model={{ type: "assembly", id: assembly.id }} boxes={uncertain_heights} />
        </section>
      )}
      {Object.entries(without_body).map(([instance, reason]) => (
        <WithoutBody key={instance} {...inAssembly} instance={instance} reason={reason} />
      ))}
    </>
  );
}

const standIns = (components: number) =>
  components === 1
    ? "a simple body, because its 3D shape is not loaded."
    : "simple bodies, because their 3D shapes are not loaded.";

const amountOf = (components: number) =>
  `${countsInWords([[components, "component"]])} ${components === 1 ? "was" : "were"}`;

const pairsThat = (amount: number, one: string, several: string) =>
  `${countsInWords([[amount, "pair"]])} ${amount === 1 ? one : several}`;

function nothingFound({ unknown_heights, without_body }: InterferenceReport): string {
  const [components, boards] = [unknown_heights.length, Object.keys(without_body).length];
  if (components + boards === 0) return "No parts overlap.";
  const missing = [countsInWords([[components, "component"]]), countsInWords([[boards, "board"]])].filter(Boolean);
  return `No overlaps found. ${missing.join(" and ")} ${components + boards === 1 ? "was" : "were"} not compared.`;
}

type Pair = Pick<Interference, "a" | "a_component" | "b" | "b_component">;

const keyOf = ({ a, a_component, b, b_component }: Pair) =>
  [a, a_component?.item, b, b_component?.item].join("/");

interface PairsProps extends InAssembly {
  heads: [string, string];
  /** What was found together, and how much. */
  lines: [Pair, string][];
}

const Pairs = ({ heads: [parts, amount], lines, ...inAssembly }: PairsProps) => (
  <table className="ui-table">
    <thead>
      <tr>
        <th>{parts}</th>
        <th className="ui-number">{amount}</th>
      </tr>
    </thead>
    <tbody>
      {lines.map(([pair, amount]) => (
        <tr key={keyOf(pair)}>
          <td>
            <Selecting {...inAssembly} pair={pair} />
          </td>
          <td className="ui-number">{amount}</td>
        </tr>
      ))}
    </tbody>
  </table>
);

interface Side {
  instance: InstanceId;
  component: ComponentName | null;
}

/** Shows both in the picture. Who looks for the cause looks for a component first, so it is named first. */
function Selecting({ project, assembly, pair }: InAssembly & { pair: Pair }) {
  const both: Side[] = [
    { instance: pair.a, component: pair.a_component },
    { instance: pair.b, component: pair.b_component },
  ];
  const sides = both.toSorted((one, other) => Number(!one.component) - Number(!other.component));
  const things = sides.map(({ instance, component }) => ({ instance, item: component?.item ?? null }));
  const isSelected = useSelection((state) => things.every((thing, index) => isSameThing(thing, state.pair[index])));
  const nameOf = ({ instance, component }: Side) => {
    const place = instanceName(project, assembly, instance);
    if (!component) return place;
    const found = componentIn(project, assembly, { instance, item: component.item });
    return `${found ? nameOnBoard(found.component) : component.reference} on ${place}`;
  };
  return (
    <button type="button" className="pn-pair" aria-current={isSelected} onClick={() => selectPair(things)}>
      {sides.map(nameOf).join(" and ")}
    </button>
  );
}

function WithoutBody({ project, assembly, instance, reason }: InAssembly & { instance: InstanceId; reason: string }) {
  const board = boardAt(project, instanceIn(assembly, instance));
  return (
    <div className="pn-form">
      <p>
        {instanceName(project, assembly, instance)} was not compared. {whyNoBody(reason)}
      </p>
      {board && (
        <div className="pn-buttons">
          <Button onClick={() => openDocument({ type: "board", id: board.id })}>Open the board</Button>
        </div>
      )}
    </div>
  );
}
