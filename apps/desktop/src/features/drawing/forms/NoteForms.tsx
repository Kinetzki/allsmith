import { useState } from "react";

import type { Drawing, Note, Removal, RenderedSheet } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { Button, ErrorNote, RoughnessInput, Section, Select, TextInput } from "../../../shared/ui";
import { chooseTool, type DrawingTool, place, remove, submit } from "../editor";
import { editNote, noteAt } from "../model/commands";
import { kindOf, type NoteDraft, notesOn } from "../model/notes";
import { sheetFrame } from "../model/sheets";
import { optionsOf } from "../model/views";
import { boxOf } from "../sheet/geometry";

const REMOVAL_NAMES: Record<Removal, string> = {
  either: "May be taken off",
  required: "Has to be taken off",
  not_allowed: "Must not be taken off",
};

/** The session accepts no longer text. */
const MOST_CHARACTERS = 500;
const GAP = 12;

const cancel = () => chooseTool({ type: "select" });

interface NoteFieldsProps {
  draft: NoteDraft;
  autoFocus?: boolean;
  onChange(draft: NoteDraft): void;
}

function NoteFields({ draft, autoFocus, onChange }: NoteFieldsProps) {
  if (draft.type === "text") {
    return (
      <TextInput
        label="Text"
        hint="Up to ten lines."
        hasLines
        maxLength={MOST_CHARACTERS}
        autoFocus={autoFocus}
        value={draft.text}
        onChange={(text) => onChange({ ...draft, text })}
      />
    );
  }
  return (
    <>
      <RoughnessInput
        label="Roughness Ra"
        autoFocus={autoFocus}
        value={draft.ra}
        onChange={(ra) => onChange({ ...draft, ra })}
      />
      <Select<Removal>
        label="Material"
        value={draft.removal}
        options={optionsOf(REMOVAL_NAMES)}
        onChange={(removal) => onChange({ ...draft, removal })}
      />
    </>
  );
}

interface NoteFormProps {
  drawing: Drawing;
  sheet: RenderedSheet | undefined;
  tool: Extract<DrawingTool, { type: "note" }>;
}

export function NoteForm({ drawing, sheet, tool }: NoteFormProps) {
  const { draft, picks } = tool;
  const isText = draft.type === "text";
  return (
    <Section title={isText ? "Add note" : "Add surface mark"}>
      <div className="dw-form">
        <NoteFields draft={draft} autoFocus onChange={(changed) => chooseTool({ ...tool, draft: changed })} />
        <p>
          Click on the sheet where the {isText ? "note" : "mark"} goes. If you pick an edge in a view first, it points
          there and moves along with the view.
        </p>
        <div className="dw-buttons">
          <Button
            disabled={!sheet || !kindOf(draft)}
            onClick={() => sheet && void place(noteAt(drawing, sheet, tool, freePlace(sheet, tool)))}
          >
            {picks.length > 0 ? "Place beside the view" : "Place in the corner"}
          </Button>
          <Button onClick={cancel}>{isText ? "Cancel" : "Done"}</Button>
        </div>
      </div>
    </Section>
  );
}

/** To the right of the view that it points into, or else in the upper left corner of the sheet. */
function freePlace(sheet: RenderedSheet, tool: NoteFormProps["tool"]): Vec2 {
  const view = tool.picks.length > 0 && sheet.views.find(({ id }) => id === tool.view);
  if (view) {
    const { x, y, width, height } = boxOf(view);
    return [x + width + GAP, y + height];
  }
  const { x, y, height } = sheetFrame(sheet).border;
  return [x + GAP, y + height - GAP];
}

export function LeaderForm() {
  return (
    <Section title="Point to an edge">
      <div className="dw-form">
        <p>Pick the edge in a view. The note stays where it is, and moves along with that view from then on.</p>
        <div className="dw-buttons">
          <Button onClick={cancel}>Cancel</Button>
        </div>
      </div>
    </Section>
  );
}

interface NoteDetailsProps {
  drawing: Drawing;
  note: Note;
  sheet: RenderedSheet | undefined;
}

export function NoteDetails({ drawing, note, sheet }: NoteDetailsProps) {
  const [draft, setDraft] = useState<NoteDraft>(note.kind);
  const kind = kindOf(draft);
  const isChanged = kind !== undefined && JSON.stringify(kind) !== JSON.stringify(note.kind);
  const problem = notesOn(sheet).find(({ id }) => id === note.id)?.problem;
  const view = drawing.views.find(({ id }) => id === note.view);
  const isText = note.kind.type === "text";
  return (
    <Section title={isText ? "Note" : "Surface mark"}>
      <form
        className="dw-form"
        onSubmit={(event) => {
          event.preventDefault();
          if (kind) void submit(editNote(drawing, { ...note, kind }));
        }}
      >
        {problem && (
          <ErrorNote>It points to nothing: {problem}. Point it to another edge, or take its arrow away.</ErrorNote>
        )}
        <NoteFields draft={draft} onChange={setDraft} />
        {view && <p>It moves along with the view {view.name}.</p>}
        <div className="dw-buttons">
          <Button onClick={() => chooseTool({ type: "leader", note: note.id })}>
            {note.on ? "Point to another edge" : "Point to an edge"}
          </Button>
          {note.on && (
            <Button onClick={() => void submit(editNote(drawing, { ...note, on: undefined }))}>
              Take the arrow away
            </Button>
          )}
        </div>
        <div className="dw-buttons">
          <Button type="submit" variant="primary" disabled={!isChanged}>
            Apply
          </Button>
          <Button icon="delete" onClick={() => void remove(drawing, { type: "note", id: note.id })}>
            {isText ? "Delete note" : "Delete mark"}
          </Button>
        </div>
      </form>
    </Section>
  );
}
