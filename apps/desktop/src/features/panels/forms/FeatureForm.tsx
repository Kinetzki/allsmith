import { useState } from "react";

import type { BodyId, Feature, FeatureId, Part, PartState } from "../../../shared/contract";
import { useLostShapes } from "../../../shared/fields/useLostShapes";
import { following, type Formulas, type FormulaSlot, withFormulas } from "../../../shared/formula/following";
import { failedPath, fieldReason } from "../../../shared/ipc/failure";
import { titleOfNew } from "../../../shared/model/features";
import { newId } from "../../../shared/model/ids";
import { selectFeature, selection } from "../../../shared/state/selection";
import { apply, useProject } from "../../../shared/state/session";
import { isSameBody } from "../../../shared/state/topology";
import { endTask, finishTask, workspace } from "../../../shared/state/workspace";
import { Button, ErrorNote, Section, Select, useAction } from "../../../shared/ui";
import {
  type Draft,
  draftOf,
  fieldsOf,
  type FormContext,
  type FormType,
  gapIn,
  hasForm,
  newDraft,
  REPEATABLE,
  toKind,
} from "./definitions";
import { FeatureField } from "./FeatureField";
import { goesOn, type MotionDraft } from "./MotionField";

const AT_END = "end";

interface FeatureFormProps {
  part: Part;
  state: PartState | undefined;
  type: FormType;
  /** The step to change. Missing when a new one is added. */
  feature?: Feature;
}

/** Enters the parameters of one step, new or existing. */
export function FeatureForm({ part, state, type, feature }: FeatureFormProps) {
  const project = useProject();
  const units = project?.units ?? "millimeters";
  const numbers = project?.numbers ?? [];
  const [context] = useState(() => contextOf(part, state, units));
  // Only what the user entered. The rest follows the step, which an agent or an undo can change meanwhile.
  const [touched, setTouched] = useState<Draft>({});
  const [touchedFormulas, setTouchedFormulas] = useState<Formulas>({});
  const sketch = (touched.sketch as FeatureId | undefined) ?? context.sketch;
  const plane = sketch === undefined ? undefined : state?.sketch_planes[sketch];
  const allFormulas = { ...feature?.formulas, ...touchedFormulas };
  const { fields: draft, formulas } = following<Draft>(
    { ...(feature ? draftOf(type, feature.kind) : newDraft(type, { ...context, sketch, plane })), ...touched },
    allFormulas,
    numbers,
  );
  // A body is mirrored or scaled once, however many copies were wanted of the motion before.
  if (type === "move_bodies" && draft.copies !== null && !goesOn(draft.motion as MotionDraft)) draft.copies = 1;
  const fields = fieldsOf(type, draft);
  // No body can be combined with itself.
  const others = (among: BodyId[]) => among.filter((body) => !draft.target || !isSameBody(body, draft.target as BodyId));
  if (type === "boolean") draft.tools = others(draft.tools as BodyId[]);
  const [after, setAfter] = useState<FeatureId | typeof AT_END>(AT_END);
  const [showGaps, setShowGaps] = useState(false);
  const { busy, failure, run, clear } = useAction();

  const position = part.features.findIndex(({ id }) => id === (feature?.id ?? after));
  const earlier = part.features.slice(0, position < 0 ? undefined : feature ? position : position + 1);
  const bodies = bodiesAfter(earlier, part, state);
  const isLost = useLostShapes(part.id, feature && state?.features[feature.id]);

  const path = failedPath(failure);
  const [failedKey, failedPart] = path.slice(path.indexOf("kind") + 1);
  const isFailurePlaced = fields.some(({ key }) => key === failedKey);
  const firstShapes = fields.find((spec) => spec.type === "shapes")?.key;

  const formulaAt = (place: string): FormulaSlot => ({
    text: allFormulas[place],
    numbers,
    onChange: (text) => {
      setTouchedFormulas((previous) => ({ ...previous, [place]: text }));
      clear();
    },
  });

  /** Several fields at once. Their numbers follow no formula any more. */
  const fill = (values: Draft) => {
    const isFilled = (place: string) => place.split(".", 1).some((key) => key in values);
    const ended = Object.keys(allFormulas).filter(isFilled).map((place) => [place, undefined]);
    setTouched((previous) => ({ ...previous, ...values }));
    setTouchedFormulas((previous) => ({ ...previous, ...Object.fromEntries(ended) }));
    clear();
  };

  const submit = () => {
    if (fields.some((spec) => gapIn(spec, draft[spec.key]))) return setShowGaps(true);
    const kind = toKind(type, draft);
    const isSaid = ([place]: [string, string]) => place.split(".", 1).some((key) => key in kind);
    const said = Object.fromEntries(Object.entries(formulas).filter(isSaid));
    const { task } = workspace.get();
    void run(async () => {
      const wanted = { kind, ...withFormulas(said, feature?.formulas) };
      if (feature) {
        await apply([{ type: "edit_feature", part: part.id, feature: feature.id, ...wanted }]);
      } else {
        const id = newId();
        const command = { type: "add_feature", part: part.id, feature: { id, name: "", ...wanted } } as const;
        await apply([{ ...command, after: after === AT_END ? null : after }]);
        if (workspace.get().task === task) selectFeature(id);
      }
      finishTask(task);
    });
  };

  return (
    <Section title={feature ? `Edit ${feature.name}` : titleOfNew(type)}>
      <form
        className="pn-form"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        {fields.map((spec) => (
          <FeatureField
            key={spec.key}
            spec={spec}
            value={draft[spec.key]}
            onChange={(value) => {
              setTouched((previous) => ({ ...previous, [spec.key]: value }));
              clear();
            }}
            draft={draft}
            onFill={fill}
            earlier={earlier}
            bodies={spec.type === "bodies" ? others(bodies) : bodies}
            points={state?.sketch_points}
            units={units}
            formulaAt={formulaAt}
            isLost={isLost}
            autoPick={spec.key === firstShapes}
            error={
              failure && spec.key === failedKey ? fieldReason(failure) : showGaps ? gapIn(spec, draft[spec.key]) : undefined
            }
            failedPart={failedPart}
          />
        ))}
        {!feature && part.features.length > 1 && (
          <Select
            label="Insert"
            value={after}
            options={[
              { value: AT_END, label: "At the end" },
              ...part.features.slice(0, -1).map(({ id, name }) => ({ value: id, label: `After ${name}` })),
            ]}
            onChange={setAfter}
          />
        )}
        {failure && !isFailurePlaced && <ErrorNote>{failure.message}</ErrorNote>}
        <div className="pn-buttons">
          <Button type="submit" variant="primary" disabled={busy}>
            {busy ? "Building…" : feature ? "Apply" : "Add"}
          </Button>
          <Button onClick={endTask}>Cancel</Button>
        </div>
      </form>
    </Section>
  );
}

/** The bodies a step can work on after the `earlier` ones, also those that a later step uses up. */
function bodiesAfter(earlier: Feature[], part: Part, state: PartState | undefined): BodyId[] {
  const usedUp = part.features.slice(earlier.length).flatMap(({ kind }) => (kind.type === "boolean" ? kind.tools : []));
  return [...(state?.bodies ?? []), ...usedUp].filter(
    (body, index, all) =>
      earlier.some(({ id }) => id === body.feature) && all.findIndex((other) => isSameBody(other, body)) === index,
  );
}

function contextOf(part: Part, state: PartState | undefined, units: FormContext["units"]): Omit<FormContext, "plane"> {
  const selected = selection.get().feature;
  const latest = (fits: (feature: Feature) => boolean) => {
    const fitting = part.features.filter(fits);
    return (fitting.find(({ id }) => id === selected) ?? fitting.at(-1))?.id;
  };
  return {
    units,
    sketch: latest(({ kind }) => kind.type === "sketch"),
    source: latest(({ kind }) => REPEATABLE.includes(kind.type)),
    bodies: state?.bodies ?? [],
  };
}

/** The form for a task, or an explanation when a step has no parameters. */
export function FeatureEditor({ part, state, feature }: { part: Part; state: PartState | undefined; feature: Feature }) {
  const { kind } = feature;
  if (hasForm(kind.type)) {
    return <FeatureForm key={`${feature.id}/${kind.type}`} part={part} state={state} type={kind.type} feature={feature} />;
  }
  return (
    <Section title={feature.name}>
      <div className="pn-form">
        {kind.type === "imported" && <p>Geometry from {kind.source_name}. It is fixed and has nothing to edit.</p>}
        <div className="pn-buttons">
          <Button onClick={endTask}>Close</Button>
        </div>
      </div>
    </Section>
  );
}
