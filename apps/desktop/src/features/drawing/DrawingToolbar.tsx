import type { Drawing, ExportFormat, Project, ViewId } from "../../shared/contract";
import type { IconName } from "../../shared/icons/paths";
import { backend } from "../../shared/ipc/backend";
import { ErrorNote, ToolButton, useAction, useShortcuts } from "../../shared/ui";
import { chooseTool, type DrawingTool, editor, remove, selectItem, useEditor } from "./editor";
import { firstModel } from "./model/views";

interface DrawingToolbarProps {
  project: Project;
  drawing: Drawing;
  /** Told where an export was written. */
  onExported(path: string): void;
}

export function DrawingToolbar({ project, drawing, onExported }: DrawingToolbarProps) {
  const { tool, selected } = useEditor((state) => state);
  const { busy, failure, run } = useAction();
  const parent = parentFor(drawing, selected?.type === "view" ? selected.id : undefined);

  const tools: { icon: IconName; label: string; start: DrawingTool | undefined; missing: string }[] = [
    { icon: "select", label: "Select", start: { type: "select" }, missing: "" },
    {
      icon: "base_view",
      label: "Base view",
      start: firstModel(project) && { type: "base_view", model: firstModel(project), direction: "front", exploded: 0 },
      missing: "The project has no parts",
    },
    {
      icon: "projected_view",
      label: "Projected",
      start: parent ? { type: "projected_view", parent } : undefined,
      missing: "Needs a base view",
    },
    {
      icon: "section_view",
      label: "Section",
      start: parent ? { type: "section_view", parent, cut: { line: "vertical", at: undefined, isFlipped: false } } : undefined,
      missing: "Needs a base view",
    },
    {
      icon: "dimension",
      label: "Dimension",
      start: parent ? { type: "dimension", view: undefined, picks: [], round: "diameter" } : undefined,
      missing: "Needs a view",
    },
    {
      icon: "hole",
      label: "Hole callout",
      start: parent ? { type: "dimension", view: undefined, picks: [], round: "hole" } : undefined,
      missing: "Needs a view",
    },
    {
      icon: "text",
      label: "Note",
      start: { type: "note", draft: { type: "text", text: "" }, view: undefined, picks: [] },
      missing: "",
    },
    {
      icon: "surface_mark",
      label: "Surface mark",
      start: { type: "note", draft: { type: "surface", removal: "either", ra: 3.2 }, view: undefined, picks: [] },
      missing: "",
    },
  ];

  const exportAs = (format: ExportFormat) =>
    run(async () => {
      const exported = await backend.exchange.exportTo({ type: "drawing", id: drawing.id }, format);
      if (exported) onExported(exported.path);
    });

  useShortcuts({
    Escape: () => {
      const { tool } = editor.get();
      if (tool.type !== "select") return chooseTool({ type: "select" });
      selectItem(null);
    },
    Delete: () => {
      const { selected } = editor.get();
      if (!selected) return false;
      void remove(drawing, selected);
    },
  });

  return (
    <div className="ui-toolbar" role="toolbar" aria-label="Drawing">
      {tools.map(({ icon, label, start, missing }) => (
        <ToolButton
          key={label}
          icon={icon}
          label={label}
          title={start ? label : `${label}: ${missing}`}
          active={start && isSameTool(start, tool)}
          disabled={!start}
          onClick={() => start && chooseTool(start)}
        />
      ))}
      <span className="ui-toolbar-divider" />
      <ToolButton icon="export" label="PDF" title="Export as PDF" disabled={busy} onClick={() => void exportAs("pdf")} />
      <ToolButton icon="export" label="DXF" title="Export as DXF" disabled={busy} onClick={() => void exportAs("dxf")} />
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </div>
  );
}

/** Some tools have a second button for another use of them. */
const isSecondUse = (tool: DrawingTool) =>
  (tool.type === "dimension" && tool.round === "hole") || (tool.type === "note" && tool.draft.type === "surface");

const isSameTool = (a: DrawingTool, b: DrawingTool) => a.type === b.type && isSecondUse(a) === isSecondUse(b);

const parentFor = ({ views }: Drawing, selected: ViewId | undefined): ViewId | undefined =>
  (views.find(({ id }) => id === selected) ?? views[0])?.id;
