import { useState } from "react";

import type { Dimension, Drawing, Project, RenderedSheet } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { Button, ErrorNote, Section, Select } from "../../../shared/ui";
import { chooseTool, type DrawingTool, place, remove, submit } from "../editor";
import { dimensionAt } from "../model/commands";
import { DIMENSION_NAMES, dimensionFor, type RoundStyle } from "../model/dimensions";
import { draftOf, toleranceOf } from "../model/tolerances";
import { optionsOf } from "../model/views";
import { boxOf } from "../sheet/geometry";
import { ToleranceFields } from "./ToleranceFields";

const ROUND_NAMES: Record<RoundStyle, string> = { diameter: "Diameter", radius: "Radius", hole: "Hole callout" };
const TEXT_GAP = 12;

interface DimensionFormProps {
  drawing: Drawing;
  sheet: RenderedSheet | undefined;
  tool: Extract<DrawingTool, { type: "dimension" }>;
}

export function DimensionForm({ drawing, sheet, tool }: DimensionFormProps) {
  const { picks, round } = tool;
  const kind = dimensionFor(picks, round);
  const isRound = picks.length === 1 && picks[0]?.curve === "circle";

  const add = () => {
    const view = sheet?.views.find(({ id }) => id === tool.view);
    if (!sheet || !view) return;
    const box = boxOf(view);
    const above: Vec2 = [box.x + box.width / 2, box.y + box.height + TEXT_GAP];
    void place(dimensionAt(drawing, sheet, tool, above));
  };

  return (
    <Section title={round === "hole" ? "Add hole callout" : "Add dimension"}>
      <div className="dw-form">
        <p>
          {round === "hole"
            ? "Pick the round edge of a hole. The step that drilled it tells how many there are, how deep they go and what head they have."
            : "Pick one straight or round edge, or two edges for the distance or angle between them."}
        </p>
        {isRound && (
          <Select<RoundStyle>
            label="Show as"
            value={round}
            options={optionsOf(ROUND_NAMES)}
            onChange={(next) => chooseTool({ ...tool, round: next })}
          />
        )}
        {kind && <p>{DIMENSION_NAMES[kind.type]} picked. Click on the sheet to place its text.</p>}
        <div className="dw-buttons">
          <Button disabled={!kind} onClick={add}>
            Place above the view
          </Button>
          <Button onClick={() => chooseTool({ type: "select" })}>Done</Button>
        </div>
      </div>
    </Section>
  );
}

interface DimensionDetailsProps {
  project: Project;
  drawing: Drawing;
  dimension: Dimension;
  sheet: RenderedSheet | undefined;
}

export function DimensionDetails({ project, drawing, dimension, sheet }: DimensionDetailsProps) {
  const [draft, setDraft] = useState(() => draftOf(dimension.tolerance));
  const tolerance = toleranceOf(draft);
  const isChanged = tolerance !== null && JSON.stringify(tolerance) !== JSON.stringify(dimension.tolerance);
  const view = sheet?.views.find(({ id }) => id === dimension.view);
  const drawn = view?.outcome.type === "drawn" ? view.outcome.dimensions : [];
  const outcome = drawn.find(({ id }) => id === dimension.id)?.outcome;
  // Only at a hole can a tolerance be the reason, when the hole has a thread.
  const advice =
    dimension.kind.type === "hole" && dimension.tolerance
      ? "Take its tolerance away, or delete it and add it again."
      : "Delete it and add it again.";
  return (
    <Section title="Dimension">
      <form
        className="dw-form"
        onSubmit={(event) => {
          event.preventDefault();
          const changed = { ...dimension, tolerance: tolerance ?? undefined };
          void submit({ type: "edit_dimension", drawing: drawing.id, dimension: changed });
        }}
      >
        <p>
          {DIMENSION_NAMES[dimension.kind.type]}
          {outcome?.type === "value" && `: ${outcome.text}`}
        </p>
        {outcome?.type === "dangling" && (
          <ErrorNote>
            It has no value: {outcome.reason}. {advice}
          </ErrorNote>
        )}
        <ToleranceFields kind={dimension.kind} units={project.units} draft={draft} onChange={setDraft} />
        <div className="dw-buttons">
          <Button type="submit" variant="primary" disabled={!isChanged}>
            Apply
          </Button>
          <Button icon="delete" onClick={() => void remove(drawing, { type: "dimension", id: dimension.id })}>
            Delete dimension
          </Button>
        </div>
      </form>
    </Section>
  );
}
