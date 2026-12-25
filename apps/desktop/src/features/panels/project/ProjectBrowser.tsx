import { useState } from "react";

import type { Command, Project } from "../../../shared/contract";
import { freeName } from "../../../shared/model/freeName";
import { newId } from "../../../shared/model/ids";
import { ITEM_TYPES, itemsOf, type ItemType, type ProjectItem } from "../../../shared/model/projectItems";
import { useCountsFailure } from "../../../shared/state/problemCounts";
import { apply, useProject } from "../../../shared/state/session";
import { openDocument, workspace } from "../../../shared/state/workspace";
import { ErrorNote, IconButton, RenameInput, Section, useAction } from "../../../shared/ui";
import { ProblemMark } from "../problems/ProblemMark";
import { ItemList } from "./ItemList";
import { type Creation, KINDS } from "./kinds";
import { whyNoNewBoard } from "./newBoard";
import { NewBoardDialog } from "./NewBoardDialog";
import { PartCopies } from "./PartCopies";

/** Those that people make and open one by one. */
const DOCUMENT_TYPES = ITEM_TYPES.filter((type) => type !== "symbol" && type !== "footprint");

const problemMark = (item: ProjectItem, name: string) =>
  (item.type === "circuit" || item.type === "board") && <ProblemMark item={item} name={name} />;

/** Everything in the project, by kind. */
export function ProjectBrowser() {
  const project = useProject();
  const countsFailure = useCountsFailure();
  const { busy, failure, run } = useAction();
  if (!project) return null;
  const change = (command: Command) => void run(() => apply([command]));

  const add = (type: ItemType, { noun, command }: Creation) =>
    run(async () => {
      const id = newId();
      const { document, task } = workspace.get();
      await apply([command(id, freeName(noun, itemsOf(project, type)))]);
      const isStillThere = workspace.get().document === document && workspace.get().task === task;
      if (isStillThere) openDocument({ type, id });
    });

  return (
    <nav aria-label="Project">
      <ProjectName name={project.name} onRename={(name) => change({ type: "rename_project", name })} />
      {DOCUMENT_TYPES.map((type) => {
        const { title, create } = KINDS[type];
        return (
          <Section
            key={type}
            title={title}
            actions={
              create ? (
                <IconButton
                  icon="insert"
                  label={`New ${create.noun.toLowerCase()}`}
                  disabled={busy}
                  onClick={() => void add(type, create)}
                />
              ) : (
                <NewBoard project={project} />
              )
            }
          >
            <ItemList {...{ project, type, change }} mark={problemMark} />
          </Section>
        );
      })}
      <PartCopies project={project} change={change} />
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
      {countsFailure && <ErrorNote>The problems could not be counted. {countsFailure.message}</ErrorNote>}
    </nav>
  );
}

/** A board needs a circuit and more than a name, so that the user is asked first. */
function NewBoard({ project }: { project: Project }) {
  const [isAsking, setAsking] = useState(false);
  const lack = whyNoNewBoard(project);
  return (
    <>
      <IconButton icon="insert" label={lack ?? "New board"} disabled={lack !== undefined} onClick={() => setAsking(true)} />
      {isAsking && <NewBoardDialog project={project} onClose={() => setAsking(false)} />}
    </>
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
