import { type ReactNode, useId, useMemo } from "react";

import type { Assembly, BoxedComponent, Project } from "../../../shared/contract";
import { sentence } from "../../../shared/ipc/failure";
import { isSameComponent, selectComponent, useSelection } from "../../../shared/state/selection";
import { groupBoxes, type NamedBox } from "./boxGroups";
import { HeightField } from "./HeightField";

interface BoxedListProps {
  project: Project;
  assembly: Assembly;
  boxes: BoxedComponent[];
}

/** Components that boxes stand in for, by the reason and the footprint. A click selects one. */
export function BoxedList({ project, assembly, boxes }: BoxedListProps) {
  const groups = useMemo(() => groupBoxes(project, assembly, boxes), [project, assembly, boxes]);
  return groups.map(({ reason, amount, kinds }) => (
    <Reason key={reason} text={sentence(reason)} amount={amount}>
      {kinds.map(({ footprint, boxes: same }) => (
        <div key={footprint?.id ?? ""} className="pn-boxed" role="group" aria-label={footprint?.name ?? "Without a footprint"}>
          <References boxes={same} />
          {footprint && (
            <>
              <p className="pn-remark">{footprint.name}</p>
              <HeightField project={project} footprint={footprint} />
            </>
          )}
        </div>
      ))}
    </Reason>
  ));
}

function Reason({ text, amount, children }: { text: string; amount: number; children: ReactNode }) {
  const id = useId();
  return (
    <div className="pn-rule" role="group" aria-labelledby={id}>
      <h3 id={id}>
        <span>{text}</span> <span className="pn-rule-amount">{amount}</span>
      </h3>
      {children}
    </div>
  );
}

function References({ boxes }: { boxes: NamedBox[] }) {
  const selected = useSelection(({ component }) => component);
  return (
    <ul className="pn-references">
      {boxes.map(({ instance, item, name }) => (
        <li key={`${instance}/${item}`}>
          <button
            type="button"
            aria-current={isSameComponent({ instance, item }, selected)}
            onClick={() => selectComponent({ instance, item })}
          >
            {name}
          </button>
        </li>
      ))}
    </ul>
  );
}
