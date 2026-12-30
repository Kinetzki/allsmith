import "./fields.css";

import { useCallback, useEffect, useId, useRef, useState } from "react";

import type { DimensionTarget, ShapeKind } from "../contract";
import { Icon } from "../icons/Icon";
import { featureName, instanceName, partOf } from "../model/lookup";
import { instanceIn, partAt } from "../model/members";
import { featureOf, isSameRef, type PickedShape, requestPicks, selection, stopPicks, useSelection } from "../state/selection";
import { useProject } from "../state/session";
import { useDocument } from "../state/workspace";
import { IconButton } from "../ui";
import { countsInWords } from "../units/count";
import type { IsLost } from "./useLostShapes";

interface ShapesFieldProps {
  label: string;
  accepts: ShapeKind[];
  value: DimensionTarget[];
  onChange(value: DimensionTarget[]): void;
  /** A second pick replaces the first. */
  single?: boolean;
  /** Says why a shape does not fit, or nothing when it does. */
  refuse?(shape: PickedShape): string | undefined;
  isLost?: IsLost | undefined;
  prompt: string;
  error?: string;
  /** Clicks in the 3D view go to this field first, and what is selected when it appears is taken. */
  autoPick?: boolean;
}

const isSameTarget = (a: DimensionTarget, b: DimensionTarget) =>
  a.instance === b.instance && isSameRef(a.shape, b.shape);

const toTarget = ({ instance, info }: PickedShape): DimensionTarget => ({ instance, shape: info.reference });

/** Holds faces and edges that are picked in the 3D view. */
export function ShapesField(props: ShapesFieldProps) {
  const { label, accepts, value, single, isLost, prompt, error, autoPick } = props;
  const id = useId();
  const [refusal, setRefusal] = useState<string>();
  const armed = useSelection((state) => state.request?.owner === id);
  const latest = useRef(props);
  useEffect(() => {
    latest.current = props;
  });

  const pick = useCallback((shape: PickedShape) => {
    const { value, onChange, single, refuse } = latest.current;
    const reason = refuse?.(shape);
    setRefusal(reason);
    if (reason) return;
    const target = toTarget(shape);
    const others = value.filter((other) => !isSameTarget(other, target));
    if (others.length < value.length) onChange(others);
    else onChange(single ? [target] : [...value, target]);
  }, []);

  const arm = useCallback(() => {
    const { accepts, prompt, value } = latest.current;
    requestPicks({ owner: id, accepts, prompt, chosen: value, onPick: pick });
  }, [id, pick]);

  useEffect(() => {
    const { autoPick, accepts, value, refuse, onChange, single } = latest.current;
    if (!autoPick || value.length > 0) return;
    const fitting = selection.get().shapes.filter((shape) => accepts.includes(shape.kind) && !refuse?.(shape));
    if (fitting.length > 0) onChange((single ? fitting.slice(0, 1) : fitting).map(toTarget));
  }, []);

  useEffect(() => {
    if (autoPick) arm();
  }, [autoPick, arm]);

  useEffect(() => {
    if (selection.get().request?.owner === id) arm();
  }, [value, arm, id]);

  useEffect(() => () => stopPicks(id), [id]);

  const noun = accepts.length > 1 ? "face or edge" : accepts[0];
  const wanted = single ? `${noun === "edge" ? "an" : "a"} ${noun}` : `one or more ${noun}s`;
  const problem = refusal ?? error;
  return (
    <div className="ui-field fd-shapes" role="group" aria-labelledby={`${id}-label`}>
      <span className="ui-field-label" id={`${id}-label`}>
        {label}
      </span>
      <div className="ui-field-control">
        <button
          type="button"
          className="fd-pick"
          aria-pressed={armed}
          aria-describedby={problem ? `${id}-error` : undefined}
          onClick={() => (armed ? stopPicks(id) : arm())}
        >
          {armed ? prompt : value.length === 0 ? `Pick ${wanted}` : summary(value)}
        </button>
        {value.length > 0 && (
          <ul className="fd-chosen">
            {value.map((target, index) => (
              <li key={index}>
                <TargetName target={target} isLost={isLost?.(target.shape) ?? false} />
                <IconButton
                  icon="close"
                  label="Remove"
                  onClick={() => props.onChange(value.filter((other) => other !== target))}
                />
              </li>
            ))}
          </ul>
        )}
        {problem && (
          <p id={`${id}-error`} className="ui-field-error" role="alert">
            {problem}
          </p>
        )}
      </div>
    </div>
  );
}

function summary(value: DimensionTarget[]): string {
  const count = (kind: ShapeKind) => value.filter(({ shape }) => shape.kind === kind).length;
  return countsInWords([
    [count("face"), "face"],
    [count("edge"), "edge"],
  ]);
}

function TargetName({ target, isLost }: { target: DimensionTarget; isLost: boolean }) {
  const project = useProject();
  const document = useDocument();
  if (!project) return null;
  const assembly = project.assemblies.find(({ id }) => id === document?.id);
  const instance = instanceIn(assembly, target.instance);
  const part = target.instance ? partAt(project, instance) : partOf(project, document);
  const owner = target.instance && assembly ? instanceName(project, assembly, target.instance) : undefined;
  // A board has no steps.
  const step = instance && "board" in instance ? undefined : featureName(part?.features ?? [], featureOf(target.shape));
  return (
    <span className={isLost ? "fd-name fd-lost" : "fd-name"}>
      <Icon name={target.shape.kind === "face" ? "shell" : "line"} size={14} />
      <span>
        {target.shape.kind === "face" ? "Face" : "Edge"} of {[owner, step].filter(Boolean).join(", ")}
        {isLost && ", no longer there"}
      </span>
    </span>
  );
}
