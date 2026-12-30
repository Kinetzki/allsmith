import type { Drawing, Project } from "../../shared/contract";
import { ErrorNote } from "../../shared/ui";
import { useEditor } from "./editor";
import { DanglingList } from "./forms/DanglingList";
import { DimensionDetails, DimensionForm } from "./forms/DimensionForms";
import { LeaderForm, NoteDetails, NoteForm } from "./forms/NoteForms";
import { PartNumberDetails } from "./forms/PartNumberDetails";
import { SheetForm } from "./forms/SheetForm";
import { TitleBlockForm } from "./forms/TitleBlockForm";
import { ViewDetails } from "./forms/ViewDetails";
import { BaseViewForm, ProjectedViewForm, SectionViewForm } from "./forms/ViewForms";
import { noteOf, numberOn } from "./model/notes";
import { useSheet } from "./useSheet";

/** Settings of the current tool, or of the selection, or of the sheet as a whole. */
export function DrawingPanel({ project, drawing }: { project: Project; drawing: Drawing }) {
  const failure = useEditor((state) => state.failure);
  return (
    <>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
      <Current project={project} drawing={drawing} />
    </>
  );
}

function Current({ project, drawing }: { project: Project; drawing: Drawing }) {
  const { tool, selected } = useEditor((state) => state);
  const sheet = useSheet(drawing.id);
  switch (tool.type) {
    case "base_view":
      return <BaseViewForm project={project} drawing={drawing} sheet={sheet} tool={tool} />;
    case "projected_view":
      return <ProjectedViewForm drawing={drawing} sheet={sheet} tool={tool} />;
    case "section_view":
      return <SectionViewForm project={project} drawing={drawing} sheet={sheet} tool={tool} />;
    case "dimension":
      return <DimensionForm drawing={drawing} sheet={sheet} tool={tool} />;
    case "note":
      return <NoteForm key={tool.draft.type} drawing={drawing} sheet={sheet} tool={tool} />;
    case "leader":
      return <LeaderForm />;
  }
  const view = selected?.type === "view" && drawing.views.find(({ id }) => id === selected.id);
  if (view) {
    const key = JSON.stringify([view.id, view.name, view.kind, view.lines, view.part_numbers]);
    return <ViewDetails key={key} project={project} drawing={drawing} view={view} sheet={sheet} />;
  }
  const dimension = selected?.type === "dimension" && drawing.dimensions.find(({ id }) => id === selected.id);
  if (dimension) {
    const key = JSON.stringify([dimension.id, dimension.tolerance]);
    return <DimensionDetails key={key} project={project} drawing={drawing} dimension={dimension} sheet={sheet} />;
  }
  const note = selected?.type === "note" && noteOf(drawing, selected.id);
  if (note) {
    return <NoteDetails key={JSON.stringify([note.id, note.kind])} drawing={drawing} note={note} sheet={sheet} />;
  }
  const part = selected?.type === "part_number" && numberOn(sheet, selected.view, selected.id);
  const numbered = part && drawing.views.find(({ id }) => id === selected.view);
  if (numbered) return <PartNumberDetails drawing={drawing} view={numbered} part={part} />;
  return (
    <>
      <DanglingList sheet={sheet} />
      <SheetForm key={JSON.stringify(drawing.sheet)} drawing={drawing} />
      <TitleBlockForm key={JSON.stringify(drawing.title_block)} drawing={drawing} />
    </>
  );
}
