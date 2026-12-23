import { useState } from "react";

import type { Command } from "../../../shared/contract";
import type { IconName } from "../../../shared/icons/paths";
import { newId } from "../../../shared/model/ids";
import { apply, useProject } from "../../../shared/state/session";
import { type DocumentRef, openDocument, useDocument, workspace } from "../../../shared/state/workspace";
import { ErrorNote, IconButton, Section, useAction } from "../../../shared/ui";
import { RenameInput, Row } from "./Row";

type DocumentType = DocumentRef["type"];

const GROUPS: { type: DocumentType; title: string; noun: string; icon: IconName }[] = [
  { type: "part", title: "Parts", noun: "Part", icon: "part" },
  { type: "assembly", title: "Assemblies", noun: "Assembly", icon: "assembly" },
  { type: "drawing", title: "Drawings", noun: "Drawing", icon: "drawing" },
];

const addCommand = (type: DocumentType, id: string, name: string): Command => {
  if (type === "part") return { type: "add_part", id, name };
  if (type === "assembly") return { type: "add_assembly", id, name };
  return { type: "add_drawing", id, name, sheet: { width: 420, height: 297, scale: 1, projection: "first" } };
};

const renameCommand = (type: DocumentType, id: string, name: string): Command => {
  if (type === "part") return { type: "rename_part", part: id, name };
  if (type === "assembly") return { type: "rename_assembly", assembly: id, name };
  return { type: "rename_drawing", drawing: id, name };
};

const deleteCommand = (type: DocumentType, id: string): Command => {
  if (type === "part") return { type: "delete_part", part: id };
  if (type === "assembly") return { type: "delete_assembly", assembly: id };
  return { type: "delete_drawing", drawing: id };
};

export function ProjectBrowser() {
  const project = useProject();
  const current = useDocument();
  const { busy, failure, run } = useAction();
  if (!project) return null;
  const documents = { part: project.parts, assembly: project.assemblies, drawing: project.drawings };

  const add = (type: DocumentType, noun: string) =>
    run(async () => {
      const id = newId();
      const { document, task } = workspace.get();
      await apply([addCommand(type, id, freeName(noun, documents[type]))]);
      const isStillThere = workspace.get().document === document && workspace.get().task === task;
      if (isStillThere) openDocument({ type, id });
    });

  return (
    <nav aria-label="Project">
      <ProjectName name={project.name} onRename={(name) => void run(() => apply([{ type: "rename_project", name }]))} />
      {GROUPS.map(({ type, title, noun, icon }) => (
        <Section
          key={type}
          title={title}
          actions={
            <IconButton
              icon="insert"
              label={`New ${noun.toLowerCase()}`}
              disabled={busy}
              onClick={() => void add(type, noun)}
            />
          }
        >
          {documents[type].length > 0 && (
            <ul className="pn-list">
              {documents[type].map(({ id, name }) => (
                <Row
                  key={id}
                  icon={icon}
                  name={name}
                  isCurrent={current?.id === id}
                  onSelect={() => openDocument({ type, id })}
                  onRename={(next) => void run(() => apply([renameCommand(type, id, next)]))}
                  onDelete={() => void run(() => apply([deleteCommand(type, id)]))}
                />
              ))}
            </ul>
          )}
        </Section>
      ))}
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </nav>
  );
}

function ProjectName({ name, onRename }: { name: string; onRename(name: string): void }) {
  const [isRenaming, setRenaming] = useState(false);
  return (
    <Section
      title={`Project ${name}`}
      actions={<IconButton icon="edit" label={`Rename ${name}`} onClick={() => setRenaming(true)} />}
    >
      {isRenaming && (
        <div className="pn-list">
          <div className="pn-item">
            <RenameInput
              name={name}
              onDone={(next) => {
                setRenaming(false);
                if (next) onRename(next);
              }}
            />
          </div>
        </div>
      )}
    </Section>
  );
}

function freeName(noun: string, existing: { name: string }[]): string {
  const used = new Set(existing.map(({ name }) => name));
  let number = 1;
  while (used.has(`${noun} ${number}`)) number += 1;
  return `${noun} ${number}`;
}
