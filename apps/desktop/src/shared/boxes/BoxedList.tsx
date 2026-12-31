import "./boxes.css";

import { type ReactNode, useId, useMemo } from "react";

import type { BoxedComponent, Project, ShownModel } from "../contract";
import { type Failure, fieldReason, sentence } from "../ipc/failure";
import { ChooseShape } from "../shapes/ChooseShape";
import { clickItem, useItemSelection } from "../state/itemSelection";
import { isSameThing, selectComponent, useSelection } from "../state/selection";
import { groupBoxes, type NamedBox, type SameFootprint } from "./boxGroups";
import { HeightField } from "./HeightField";
import { keepLostRefusal, madeUpHeight } from "./heights";

interface BoxedListProps {
  project: Project;
  /** Where they are seen. */
  model: ShownModel;
  boxes: BoxedComponent[];
}

/** Components without a 3D shape of their own, by the reason and the footprint. A click selects one. */
export function BoxedList({ project, model, boxes }: BoxedListProps) {
  const groups = useMemo(() => groupBoxes(project, model, boxes), [project, model, boxes]);
  return groups.map(({ reason, amount, kinds }) => (
    <Reason key={reason} text={sentence(reason)} amount={amount}>
      {kinds.map((kind) => (
        <Kind key={kind.footprint?.id ?? ""} project={project} kind={kind} />
      ))}
    </Reason>
  ));
}

function Kind({ project, kind: { footprint, boxes } }: { project: Project; kind: SameFootprint }) {
  const madeUp = boxes[0] && madeUpHeight(boxes[0].height, project.units);
  const keep = (failure: Failure) =>
    keepLostRefusal(`The 3D shapes of ${footprint?.name} stay as they were. ${fieldReason(failure)}`);
  return (
    <div className="bx-kind" role="group" aria-label={footprint?.name ?? "Without a footprint"}>
      <References boxes={boxes} />
      {footprint && (
        <>
          <p className="bx-remark">{footprint.name}</p>
          {madeUp && <p className="bx-remark">{madeUp}</p>}
          <HeightField project={project} footprint={footprint} />
          <ChooseShape footprint={footprint} units={project.units} onLost={keep} />
        </>
      )}
    </div>
  );
}

function Reason({ text, amount, children }: { text: string; amount: number; children: ReactNode }) {
  const id = useId();
  return (
    <div className="bx-reason" role="group" aria-labelledby={id}>
      <h3 id={id}>
        <span>{text}</span> <span className="bx-amount">{amount}</span>
      </h3>
      {children}
    </div>
  );
}

/** In an assembly a component is selected with the place of its board, on a board by itself like in its flat picture. */
function References({ boxes }: { boxes: NamedBox[] }) {
  const component = useSelection((state) => state.component);
  const items = useItemSelection((state) => state.selected);
  return (
    <ul className="bx-references">
      {boxes.map(({ instance, item, name }) => (
        <li key={`${instance}/${item}`}>
          <button
            type="button"
            aria-current={instance === null ? items.includes(item) : isSameThing({ instance, item }, component)}
            onClick={() => (instance === null ? clickItem(item, false) : selectComponent({ instance, item }))}
          >
            {name}
          </button>
        </li>
      ))}
    </ul>
  );
}
