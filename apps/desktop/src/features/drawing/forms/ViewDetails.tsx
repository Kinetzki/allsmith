import { useState } from "react";

import type { Drawing, DrawingView, Project, RenderedSheet, ViewDirection, ViewKind, ViewSide } from "../../../shared/contract";
import { sentence } from "../../../shared/ipc/failure";
import { Button, Checkbox, ErrorNote, LengthInput, Section, Select, Slider, TextInput } from "../../../shared/ui";
import { remove, submit } from "../editor";
import { axesOf, positionOf } from "../model/axes";
import { editView } from "../model/commands";
import { placeFor } from "../model/placing";
import { cutOf, sectionKind } from "../model/sections";
import { showsAssembly } from "../model/subjects";
import {
  explodedTo,
  linesOf,
  modelKey,
  modelOfKey,
  modelOptions,
  optionsOf,
  SIDE_NAMES,
  VIEW_NAMES,
  withKind,
  withLines,
  withNumbers,
} from "../model/views";

interface ViewDetailsProps {
  project: Project;
  drawing: Drawing;
  view: DrawingView;
  sheet: RenderedSheet | undefined;
}

export function ViewDetails({ project, drawing, view, sheet }: ViewDetailsProps) {
  const [draft, setDraft] = useState(view);
  const lines = linesOf(draft);
  const outcome = sheet?.views.find(({ id }) => id === view.id)?.outcome;
  const isChanged = JSON.stringify(draft) !== JSON.stringify({ ...view, position: draft.position });
  const { kind } = draft;
  const isAssembly = kind.type === "base" ? kind.model.type === "assembly" : showsAssembly(drawing, view.id);
  const children = drawing.views.filter(({ kind }) => kind.type !== "base" && kind.parent === view.id).length;
  return (
    <Section title="View">
      <form
        className="dw-form"
        onSubmit={(event) => {
          event.preventDefault();
          void submit(editView(drawing, { ...draft, position: placeFor(sheet, view, kind) }));
        }}
      >
        <TextInput label="Name" value={draft.name} onChange={(name) => setDraft({ ...draft, name })} />
        <KindFields project={project} sheet={sheet} kind={kind} onChange={(changed) => setDraft(withKind(draft, changed))} />
        <Checkbox
          label="Hidden lines"
          value={lines.hidden}
          onChange={(hidden) => setDraft(withLines(draft, { ...lines, hidden }))}
        />
        <Checkbox
          label="Smooth edges, such as where a rounding begins"
          value={lines.smooth}
          onChange={(smooth) => setDraft(withLines(draft, { ...lines, smooth }))}
        />
        {(isAssembly || draft.part_numbers) && (
          <Checkbox
            label="Part numbers in circles"
            value={draft.part_numbers !== undefined}
            onChange={(isOn) => setDraft(withNumbers(draft, view, isOn))}
          />
        )}
        {outcome?.type === "failed" && <ErrorNote>{sentence(outcome.reason)}</ErrorNote>}
        {children > 0 && <p>{children === 1 ? "One view depends" : `${children} views depend`} on this one.</p>}
        <div className="dw-buttons">
          <Button type="submit" variant="primary" disabled={!isChanged}>
            Apply
          </Button>
          <Button icon="delete" onClick={() => void remove(drawing, { type: "view", id: view.id })}>
            Delete view
          </Button>
        </div>
      </form>
    </Section>
  );
}

interface KindFieldsProps {
  project: Project;
  sheet: RenderedSheet | undefined;
  kind: ViewKind;
  onChange(kind: ViewKind): void;
}

function KindFields({ project, sheet, kind, onChange }: KindFieldsProps) {
  if (kind.type === "base") {
    return (
      <>
        <Select
          label="Model"
          value={modelKey(kind.model)}
          options={modelOptions(project)}
          onChange={(key) => onChange(explodedTo({ ...kind, model: modelOfKey(key) ?? kind.model }, 0))}
        />
        <Select<ViewDirection>
          label="Seen from"
          value={kind.direction}
          options={optionsOf(VIEW_NAMES)}
          onChange={(direction) => onChange({ ...kind, direction })}
        />
        {kind.model.type === "assembly" && (
          <Slider label="Exploded" value={kind.exploded ?? 0} onChange={(exploded) => onChange(explodedTo(kind, exploded))} />
        )}
      </>
    );
  }
  if (kind.type === "projected") {
    if (!positionOf(sheet, kind.parent)) return <p>The side can be changed once its parent view is drawn.</p>;
    return (
      <Select<ViewSide>
        label="Side"
        value={kind.side}
        options={optionsOf(SIDE_NAMES)}
        onChange={(side) => onChange({ ...kind, side })}
      />
    );
  }
  const axes = axesOf(sheet, kind.parent);
  if (!axes) return <p>The cut can be changed once its parent view is drawn.</p>;
  const cut = cutOf(kind, axes);
  if (!cut) return <p>This section is cut at an angle that can only be changed by an agent.</p>;
  return (
    <>
      <LengthInput
        label="Position"
        value={cut.at}
        units={project.units}
        onChange={(at) => at !== undefined && onChange(sectionKind(kind.parent, axes, { ...cut, at }))}
      />
      <Checkbox
        label={cut.line === "vertical" ? "Look to the left" : "Look down"}
        value={cut.isFlipped}
        onChange={(isFlipped) => onChange(sectionKind(kind.parent, axes, { ...cut, isFlipped }))}
      />
    </>
  );
}
