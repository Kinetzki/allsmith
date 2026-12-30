import { useCallback } from "react";

import { BoxedList } from "../../../shared/boxes/BoxedList";
import type { Assembly, ComponentName, InstanceId, Interference, InterferenceReport, Project } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { componentIn, nameOnBoard } from "../../../shared/model/boardComponents";
import { whyNoBody } from "../../../shared/model/boxes";
import { instanceName } from "../../../shared/model/lookup";
import { boardAt, instanceIn } from "../../../shared/model/members";
import { isSameComponent, type PickedComponent, selectComponent, useSelection } from "../../../shared/state/selection";
import { openDocument } from "../../../shared/state/workspace";
import { Button } from "../../../shared/ui";
import { countsInWords } from "../../../shared/units/count";
import { formatVolume } from "../../../shared/units/length";
import { CheckPanel } from "./Checks";

const TEXTS = {
  asking: "Checking…",
  again: "Check again",
  outdated: "The assembly has changed since this was checked.",
};

interface InAssembly {
  project: Project;
  assembly: Assembly;
}

export function InterferencePanel({ project, assembly }: InAssembly) {
  const { id } = assembly;
  const ask = useCallback(() => backend.query.interference(id), [id]);
  return (
    <CheckPanel<InterferenceReport> title="Interference" texts={TEXTS} ask={ask}>
      {(report) => <Report project={project} assembly={assembly} report={report} />}
    </CheckPanel>
  );
}

function Report({ project, assembly, report }: InAssembly & { report: InterferenceReport }) {
  const { overlaps, unknown_heights, boxes, without_body } = report;
  const inAssembly = { project, assembly };
  return (
    <>
      {overlaps.length === 0 ? (
        <p className="ui-empty">{nothingFound(report)}</p>
      ) : (
        <table className="ui-table">
          <thead>
            <tr>
              <th>Parts</th>
              <th className="ui-number">Overlap</th>
            </tr>
          </thead>
          <tbody>
            {overlaps.map((overlap) => (
              <Overlap key={keyOf(overlap)} {...inAssembly} overlap={overlap} />
            ))}
          </tbody>
        </table>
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

function nothingFound({ unknown_heights, without_body }: InterferenceReport): string {
  const [components, boards] = [unknown_heights.length, Object.keys(without_body).length];
  if (components + boards === 0) return "No parts overlap.";
  const missing = [countsInWords([[components, "component"]]), countsInWords([[boards, "board"]])].filter(Boolean);
  return `No overlaps found. ${missing.join(" and ")} ${components + boards === 1 ? "was" : "were"} not compared.`;
}

const keyOf = ({ a, a_component, b, b_component }: Interference) =>
  [a, a_component?.item, b, b_component?.item].join("/");

interface Side {
  instance: InstanceId;
  component: ComponentName | null;
}

/** Two bodies in the same place. Who looks for the cause looks for a component first, so it is named first. */
function Overlap({ project, assembly, overlap }: InAssembly & { overlap: Interference }) {
  const { a, a_component, b, b_component, volume } = overlap;
  const sides: Side[] = [
    { instance: a, component: a_component },
    { instance: b, component: b_component },
  ];
  const [first, second] = sides.toSorted((one, other) => Number(!one.component) - Number(!other.component));
  const nameOf = ({ instance, component }: Side) => {
    const place = instanceName(project, assembly, instance);
    if (!component) return place;
    const found = componentIn(project, assembly, { instance, item: component.item });
    return `${found ? nameOnBoard(found.component) : component.reference} on ${place}`;
  };
  const text = [first, second].flatMap((side) => (side ? nameOf(side) : [])).join(" and ");
  const component = first?.component && { instance: first.instance, item: first.component.item };
  return (
    <tr>
      <td>{component ? <Selecting component={component} text={text} /> : text}</td>
      <td className="ui-number">{formatVolume(volume, project.units)}</td>
    </tr>
  );
}

function Selecting({ component, text }: { component: PickedComponent; text: string }) {
  const isSelected = useSelection((state) => isSameComponent(component, state.component));
  return (
    <button type="button" className="pn-overlap" aria-current={isSelected} onClick={() => selectComponent(component)}>
      {text}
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
