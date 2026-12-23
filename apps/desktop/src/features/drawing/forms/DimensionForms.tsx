import type { Dimension, Drawing, RenderedSheet } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { Button, ErrorNote, Section, Select } from "../../../shared/ui";
import { chooseTool, type DrawingTool, place, remove } from "../editor";
import { dimensionAt } from "../model/commands";
import { DIMENSION_NAMES, dimensionFor, type RoundStyle } from "../model/dimensions";
import { optionsOf } from "../model/views";
import { boxOf } from "../sheet/geometry";

const ROUND_NAMES: Record<RoundStyle, string> = { diameter: "Diameter", radius: "Radius" };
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
    <Section title="Add dimension">
      <div className="dw-form">
        <p>Pick one straight or round edge, or two edges for the distance or angle between them.</p>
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
  drawing: Drawing;
  dimension: Dimension;
  sheet: RenderedSheet | undefined;
}

export function DimensionDetails({ drawing, dimension, sheet }: DimensionDetailsProps) {
  const view = sheet?.views.find(({ id }) => id === dimension.view);
  const drawn = view?.outcome.type === "drawn" ? view.outcome.dimensions : [];
  const outcome = drawn.find(({ id }) => id === dimension.id)?.outcome;
  return (
    <Section title="Dimension">
      <div className="dw-form">
        <p>
          {DIMENSION_NAMES[dimension.kind.type]}
          {outcome?.type === "value" && `: ${outcome.text}`}
        </p>
        {outcome?.type === "dangling" && (
          <ErrorNote>It has no value: {outcome.reason}. Delete it and add it again.</ErrorNote>
        )}
        <div className="dw-buttons">
          <Button icon="delete" onClick={() => void remove(drawing, { type: "dimension", id: dimension.id })}>
            Delete dimension
          </Button>
        </div>
      </div>
    </Section>
  );
}
