import type { Drawing, Project, RenderedSheet, RenderedView, ViewDirection, ViewSide } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { Button, Checkbox, LengthInput, Section, Select, Slider } from "../../../shared/ui";
import { chooseTool, type DrawingTool, place } from "../editor";
import { positionOf } from "../model/axes";
import { viewAt } from "../model/commands";
import { positionBeside, sideOf } from "../model/placing";
import { SIDE_NAMES, VIEW_NAMES, modelKey, modelOfKey, modelOptions, optionsOf } from "../model/views";

interface Placing<T extends DrawingTool = DrawingTool> {
  drawing: Drawing;
  sheet: RenderedSheet | undefined;
  tool: T;
}

type FormProps<T extends DrawingTool["type"]> = Placing<Extract<DrawingTool, { type: T }>>;

/** Adds the view without a click on the sheet. */
const placeAt = ({ drawing, sheet, tool }: Placing, at: Vec2) => void place(viewAt(drawing, sheet, tool, at));

const cancel = () => chooseTool({ type: "select" });

export function BaseViewForm({ project, ...placing }: FormProps<"base_view"> & { project: Project }) {
  const { drawing, tool } = placing;
  const { width, height } = drawing.sheet;
  return (
    <Section title="Add base view">
      <div className="dw-form">
        <Select
          label="Model"
          value={modelKey(tool.model)}
          options={modelOptions(project)}
          onChange={(key) => chooseTool({ ...tool, model: modelOfKey(key), exploded: 0 })}
        />
        <Select<ViewDirection>
          label="Seen from"
          value={tool.direction}
          options={optionsOf(VIEW_NAMES)}
          onChange={(direction) => chooseTool({ ...tool, direction })}
        />
        {tool.model?.type === "assembly" && (
          <Slider label="Exploded" value={tool.exploded} onChange={(exploded) => chooseTool({ ...tool, exploded })} />
        )}
        <p>Click on the sheet to place it.</p>
        <div className="dw-buttons">
          <Button onClick={() => placeAt(placing, [width / 2, height / 2])}>Place in the middle</Button>
          <Button onClick={cancel}>Cancel</Button>
        </div>
      </div>
    </Section>
  );
}

interface ParentSelectProps {
  drawing: Drawing;
  value: string;
  onChange(parent: string): void;
}

function ParentSelect({ drawing, value, onChange }: ParentSelectProps) {
  const options = drawing.views.map(({ id, name }) => ({ value: id, label: name }));
  return <Select label="From view" value={value} options={options} onChange={onChange} />;
}

export function ProjectedViewForm(placing: FormProps<"projected_view">) {
  const { drawing, sheet, tool } = placing;
  const parent = positionOf(sheet, tool.parent);
  return (
    <Section title="Add projected view">
      <div className="dw-form">
        <ParentSelect drawing={drawing} value={tool.parent} onChange={(parent) => chooseTool({ ...tool, parent })} />
        <p>Click beside the view, or choose a side:</p>
        <div className="dw-buttons">
          {(Object.keys(SIDE_NAMES) as ViewSide[]).map((side) => (
            <Button key={side} disabled={!parent} onClick={() => parent && placeAt(placing, positionBeside(parent, side))}>
              {SIDE_NAMES[side]}
            </Button>
          ))}
        </div>
        <div className="dw-buttons">
          <Button onClick={cancel}>Cancel</Button>
        </div>
      </div>
    </Section>
  );
}

const LINES = { vertical: "Vertical", horizontal: "Horizontal" };

export function SectionViewForm({ project, ...placing }: FormProps<"section_view"> & { project: Project }) {
  const { drawing, sheet, tool } = placing;
  const { cut } = tool;
  const parent = sheet?.views.find(({ id }) => id === tool.parent);
  const change = (part: Partial<typeof cut>) => chooseTool({ ...tool, cut: { ...cut, ...part } });
  const [away, back] = cut.line === "vertical" ? (["right", "left"] as const) : (["above", "below"] as const);
  return (
    <Section title="Add section view">
      <div className="dw-form">
        <ParentSelect
          drawing={drawing}
          value={tool.parent}
          onChange={(parent) => chooseTool({ ...tool, parent, cut: { ...cut, at: undefined } })}
        />
        <Select<keyof typeof LINES>
          label="Cutting line"
          value={cut.line}
          options={optionsOf(LINES)}
          onChange={(line) => change({ line, at: undefined })}
        />
        <LengthInput
          label="Position"
          value={cut.at}
          units={project.units}
          hint="Measured on the model from its origin."
          onChange={(at) => change({ at })}
        />
        <Checkbox
          label={cut.line === "vertical" ? "Look to the left" : "Look down"}
          value={cut.isFlipped}
          onChange={(isFlipped) => change({ isFlipped })}
        />
        <p>{cut.at === undefined ? "Click on the view where it is cut." : "Click on the sheet to place the section."}</p>
        <div className="dw-buttons">
          <Button
            disabled={cut.at === undefined || !parent?.axes}
            onClick={() =>
              sheet && parent && placeAt(placing, positionBeside(parent.position, freeSide(sheet, parent, [away, back])))
            }
          >
            Place beside the view
          </Button>
          <Button onClick={cancel}>Cancel</Button>
        </div>
      </div>
    </Section>
  );
}

function freeSide({ views }: RenderedSheet, parent: RenderedView, [first, second]: readonly [ViewSide, ViewSide]): ViewSide {
  const taken = views.some(({ id, position }) => id !== parent.id && sideOf(parent.position, position) === first);
  return taken ? second : first;
}
