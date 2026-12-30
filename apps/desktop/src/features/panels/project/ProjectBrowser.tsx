import { useState } from "react";

import type { Command, Project } from "../../../shared/contract";
import { freeName } from "../../../shared/model/freeName";
import { newId } from "../../../shared/model/ids";
import { itemsOf, type ProjectItem } from "../../../shared/model/projectItems";
import { useCountsFailure } from "../../../shared/state/problemCounts";
import { apply, useProject } from "../../../shared/state/session";
import { openDocument, useMode, workspace } from "../../../shared/state/workspace";
import { ErrorNote, IconButton, RenameInput, Section, useAction } from "../../../shared/ui";
import { ProblemMark } from "../problems/ProblemMark";
import { ItemList } from "./ItemList";
import { type Creation, KINDS } from "./kinds";
import { whyNoNewBoard } from "./newBoard";
import { NewBoardDialog } from "./NewBoardDialog";
import { Numbers } from "./Numbers";
import { PartCopies } from "./PartCopies";

const problemMark = (item: ProjectItem, name: string) =>
  (item.type === "circuit" || item.type === "board") && <ProblemMark item={item} name={name} />;

/** What the project has for the open mode. */
export function ProjectBrowser() {
  const project = useProject();
  const mode = useMode();
  const countsFailure = useCountsFailure();
  const { busy, failure, run } = useAction();
  if (!project) return null;
  const change = (command: Command) => void run(() => apply([command]));

  const add = ({ noun, command }: Creation) =>
    run(async () => {
      const id = newId();
      const { document, task } = workspace.get();
      await apply([command(id, freeName(noun, itemsOf(project, mode)))]);
      const isStillThere = workspace.get().document === document && workspace.get().task === task;
      if (isStillThere) openDocument({ type: mode, id });
    });

  const { title, create } = KINDS[mode];
  return (
    <nav aria-label="Project">
      <ProjectName name={project.name} onRename={(name) => change({ type: "rename_project", name })} />
      <Section
        title={title}
        actions={
          create ? (
            <IconButton
              icon="insert"
              label={`New ${create.noun.toLowerCase()}`}
              disabled={busy}
              onClick={() => void add(create)}
            />
          ) : (
            <NewBoard project={project} />
          )
        }
      >
        <ItemList type={mode} {...{ project, change }} mark={problemMark} />
      </Section>
      {mode === "part" && <Numbers numbers={project.numbers} />}
      {mode === "circuit" && <PartCopies type="symbol" {...{ project, change }} />}
      {mode === "circuit" && <PartCopies type="simulation_model" {...{ project, change }} />}
      {mode === "board" && <PartCopies type="footprint" {...{ project, change }} />}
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
