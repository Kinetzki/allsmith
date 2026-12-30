import { useEffect, useState } from "react";

import type { DisplayUnits } from "../../shared/contract";
import { draftOfPlane, isCompletePlane, type PlaneDraft, PlaneField, refusedPlane } from "../../shared/fields/PlaneField";
import { useLostShapes } from "../../shared/fields/useLostShapes";
import { withFormulas } from "../../shared/formula/following";
import type { PlaneFrame } from "../../shared/geometry/camera";
import { Icon } from "../../shared/icons/Icon";
import { fieldReason, sentence } from "../../shared/ipc/failure";
import { useProject, useSession } from "../../shared/state/session";
import { formatAngle } from "../../shared/units/angle";
import { formatLengthWithUnit } from "../../shared/units/length";
import { Button, DeleteButton, ErrorNote, Section } from "../../shared/ui";
import {
  commit,
  editor,
  openInput,
  resetEditor,
  type SketchRef,
  togglePlaneForm,
  toggleSelected,
  useEditor,
} from "./editor";
import { followed, RULE_LABELS, ruleValue } from "./model/constraints";
import { TOOL_HINTS } from "./model/drafting";
import { WISH_HINTS } from "./model/wishes";
import { usePlaneEntry } from "./usePlaneEntry";
import type { OpenSketch } from "./useSketch";
import { useSketchCommands } from "./useSketchCommands";

interface SketchPanelProps {
  target: SketchRef;
  plane: PlaneFrame | undefined;
}

/** Nothing in here carries over from one sketch to the next. */
export const SketchPanel = (props: SketchPanelProps) => <Panel key={props.target.feature} {...props} />;

function Panel({ target, plane }: SketchPanelProps) {
  const { open, isLocked, canRemove, remove, canLetGo, letGo } = useSketchCommands(target);
  const units = useProject()?.units ?? "millimeters";
  const failure = useEditor((state) => state.failure);
  const isMoving = useEditor((state) => state.isMoving);
  useEffect(() => resetEditor, []);
  if (!open) return null;
  const isFollowing = open.sketch.entities.some(({ follows }) => follows !== undefined);
  return (
    <>
      <Section title={open.name}>
        <div className="sk-status">
          <Freedom open={open} />
          {isFollowing && plane && <p>Purple geometry follows edges of the body.</p>}
          <Hint />
          {failure && !(isMoving && refusedPlane(failure).error) && <ErrorNote>{fieldReason(failure)}</ErrorNote>}
          {!plane && <p>{missingPlaneHint(open)}</p>}
          <div className="sk-actions">
            <Button disabled={isLocked} onClick={togglePlaneForm}>
              Change plane
            </Button>
            {isFollowing && (
              <Button disabled={!canLetGo} onClick={() => void letGo()}>
                {open.strays.length > 0 ? "Let go of lost edges" : "Let go of edges"}
              </Button>
            )}
            <Button icon="delete" disabled={!canRemove} onClick={() => void remove()}>
              Delete selected
            </Button>
          </div>
        </div>
        {isMoving && <PlaneChange open={open} onDone={() => editor.set({ isMoving: false })} />}
      </Section>
      <ConstraintList {...{ open, units, isLocked }} />
    </>
  );
}

function Freedom({ open: { status, sketch } }: { open: OpenSketch }) {
  if (status?.type === "failed") return <ErrorNote>{sentence(status.message)}</ErrorNote>;
  if (status?.type === "skipped") return <ErrorNote>An earlier step that this sketch depends on is broken.</ErrorNote>;
  if (status?.type === "off") return <p className="sk-freedom">This sketch, or a step that it needs, is switched off.</p>;
  if (sketch.entities.length === 0) return <p className="sk-freedom">The sketch is empty.</p>;
  const free = status?.type === "ok" ? status.under_constrained.length : 0;
  return free > 0 ? (
    <p className="sk-freedom sk-freedom-open">Blue geometry can still move.</p>
  ) : (
    <p className="sk-freedom sk-freedom-closed">
      <Icon name="check" size={14} /> Fully constrained
    </p>
  );
}

/** A sketch that could not be built has no place in the model to draw on. */
function missingPlaneHint({ status, strays }: OpenSketch): string {
  if (status?.type === "off") return "The sketch can be drawn on again once the step is switched on.";
  if (strays.length > 0) return "Let go of the lost edges to draw on it again. Their lines stay where they were.";
  const isFaceLost = status?.type === "failed" && (status.code === "REF_LOST" || status.code === "REF_AMBIGUOUS");
  return isFaceLost
    ? "The face this sketch lies on cannot be found. Choose another plane to draw on it again."
    : "The sketch can be drawn on again once this is repaired.";
}

function Hint() {
  const tool = useEditor((state) => state.tool);
  const clicks = useEditor((state) => state.draft.anchors.length);
  if (tool === "select") return <p>Select geometry to constrain it, or drag it. Double-click a dimension to edit it.</p>;
  if (tool === "take_edges") return <p>Click an edge of the body, or a face for all its edges.</p>;
  if (tool === "insert_dxf") return <p>Click where the middle of the drawing goes.</p>;
  return <p>{{ ...TOOL_HINTS, ...WISH_HINTS }[tool][clicks]}</p>;
}

function ConstraintList({ open, units, isLocked }: { open: OpenSketch; units: DisplayUnits; isLocked: boolean }) {
  const selected = useEditor((state) => state.selected);
  const conflicts = useEditor((state) => state.conflicts);
  const isWaiting = useSession((state) => state.pending > 0);
  const { constraints } = open.sketch;
  return (
    <Section title={`Constraints (${constraints.length})`}>
      {constraints.length === 0 && <p className="ui-empty">None yet.</p>}
      <ul className="sk-list">
        {constraints.map(({ id, rule, formula }) => {
          const { label, icon } = RULE_LABELS[rule.type];
          const value = ruleValue(rule);
          const amount = value && (value.isAngle ? `${formatAngle(value.amount)}°` : formatLengthWithUnit(value.amount, units));
          return (
            <li key={id} className={conflicts.includes(id) ? "sk-conflict" : undefined}>
              <button
                type="button"
                className="sk-row"
                aria-pressed={selected.includes(id)}
                onClick={(event) => toggleSelected(id, event.ctrlKey || event.shiftKey)}
              >
                <Icon name={icon} size={14} />
                <span>{label}</span>
                {conflicts.includes(id) && <span className="sk-conflict-note">Conflict</span>}
              </button>
              {amount && (
                <button
                  type="button"
                  className="sk-value"
                  disabled={isLocked}
                  aria-label={`Edit ${label} ${amount}`}
                  title={formula && `= ${formula}`}
                  onClick={() => openInput({ rule, constraint: id, formula })}
                >
                  {followed(amount, formula)}
                </button>
              )}
              <DeleteButton
                label={`Delete ${label}`}
                disabled={isLocked || isWaiting}
                onDelete={() => {
                  editor.set({ selected: [] });
                  void commit(open, [{ type: "remove_constraint", constraint: id }], "Delete constraint");
                }}
              />
            </li>
          );
        })}
      </ul>
    </Section>
  );
}

interface PlaneChangeProps {
  open: OpenSketch;
  onDone(): void;
}

function PlaneChange({ open, onDone }: PlaneChangeProps) {
  const [chosen, choose] = useState<PlaneDraft>();
  const failure = useEditor((state) => state.failure);
  const isWaiting = useSession((state) => state.pending > 0);
  const isLost = useLostShapes(open.part, open.strays.length > 0 ? undefined : open.status);
  const { plane, formulas, field } = usePlaneEntry(open, chosen ?? draftOfPlane(open.sketch.plane), open.formulas);
  return (
    <form
      className="sk-form"
      onSubmit={(event) => {
        event.preventDefault();
        if (!isCompletePlane(plane)) return;
        const edit = { type: "set_plane", plane, ...withFormulas(formulas, open.formulas) } as const;
        void commit(open, [edit], "Move sketch to another plane").then((done) => {
          if (done) onDone();
        });
      }}
    >
      <PlaneField label="Plane" {...field} {...refusedPlane(failure)} onChange={choose} isLost={isLost} />
      <div className="sk-actions">
        <Button type="submit" variant="primary" disabled={isWaiting || !isCompletePlane(plane)}>
          Move sketch
        </Button>
        <Button onClick={onDone}>Cancel</Button>
      </div>
    </form>
  );
}
