import { useState } from "react";

import type { BoardId, Command, DisplayUnits, Project } from "../../../shared/contract";
import { freeName } from "../../../shared/model/freeName";
import { newId } from "../../../shared/model/ids";
import { itemsOf, type ProjectItem } from "../../../shared/model/projectItems";
import { useCountsFailure } from "../../../shared/state/problemCounts";
import { apply, useProject } from "../../../shared/state/session";
import { openDocument, useMode, workspace } from "../../../shared/state/workspace";
import { ErrorNote, IconButton, type MenuEntry, RenameInput, Section, useAction } from "../../../shared/ui";
import { ProblemMark } from "../problems/ProblemMark";
import { CaseDialog } from "./CaseDialog";
import { ItemList } from "./ItemList";
import { KINDS } from "./kinds";
import { whyNoNewBoard } from "./newBoard";
import { NewBoardDialog } from "./NewBoardDialog";
import { Numbers } from "./Numbers";
import { PartCopies } from "./PartCopies";
import { StandardPartDialog } from "./StandardPartDialog";

const problemMark = (item: ProjectItem, name: string) =>
  (item.type === "circuit" || item.type === "board") && <ProblemMark item={item} name={name} />;

/** The board that was open last, or else any. */
const boardAtHand = ({ boards }: Project): BoardId | undefined =>
  (boards.find(({ id }) => id === workspace.get().latest.board?.id) ?? boards[0])?.id;

/** What the project has for the open mode. */
export function ProjectBrowser() {
  const project = useProject();
  const mode = useMode();
  const countsFailure = useCountsFailure();
  const { busy, failure, run } = useAction();
  const [boardForCase, askForCase] = useState<BoardId>();
  if (!project) return null;
  const change = (command: Command) => void run(() => apply([command]));

  /** Opens it as well, unless the user has gone on to something else by then. */
  const add = (command: (id: string) => Command) =>
    run(async () => {
      const id = newId();
      const { document, task } = workspace.get();
      await apply([command(id)]);
      const isStillThere = workspace.get().document === document && workspace.get().task === task;
      if (isStillThere) openDocument({ type: mode, id });
    });

  const entriesFor = ({ type, id }: ProjectItem): MenuEntry[] | undefined => {
    if (type === "board") return [{ type: "item", label: "Make a case…", run: () => askForCase(id) }];
    if (type !== "part") return undefined;
    const duplicate = () => void add((copy) => ({ type: "duplicate_part", part: id, id: copy, name: "" }));
    return [{ type: "item", label: "Duplicate", disabled: busy, run: duplicate }];
  };

  const { title, create } = KINDS[mode];
  return (
    <nav aria-label="Project">
      <ProjectName name={project.name} onRename={(name) => change({ type: "rename_project", name })} />
      <Section
        title={title}
        actions={
          create ? (
            <>
              {mode === "part" && (
                <>
                  <StandardPart units={project.units} />
                  <IconButton
                    icon="case"
                    label={project.boards.length > 0 ? "Case for a board" : "Case for a board: needs a board"}
                    disabled={project.boards.length === 0}
                    onClick={() => askForCase(boardAtHand(project))}
                  />
                </>
              )}
              <IconButton
                icon="insert"
                label={`New ${create.noun.toLowerCase()}`}
                disabled={busy}
                onClick={() => void add((id) => create.command(id, freeName(create.noun, itemsOf(project, mode))))}
              />
            </>
          ) : (
            <NewBoard project={project} />
          )
        }
      >
        <ItemList type={mode} {...{ project, change }} mark={problemMark} more={entriesFor} />
      </Section>
      {mode === "part" && <Numbers numbers={project.numbers} />}
      {mode === "circuit" && <PartCopies type="symbol" {...{ project, change }} />}
      {mode === "circuit" && <PartCopies type="simulation_model" {...{ project, change }} />}
      {mode === "board" && <PartCopies type="footprint" {...{ project, change }} />}
      {boardForCase !== undefined && (
        <CaseDialog project={project} board={boardForCase} onClose={() => askForCase(undefined)} />
      )}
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

function StandardPart({ units }: { units: DisplayUnits }) {
  const [isAsking, setAsking] = useState(false);
  return (
    <>
      <IconButton icon="standard_part" label="Standard part" onClick={() => setAsking(true)} />
      {isAsking && <StandardPartDialog units={units} onClose={() => setAsking(false)} />}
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
