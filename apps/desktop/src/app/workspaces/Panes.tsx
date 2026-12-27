import "./panes.css";

import { type CSSProperties, memo, type SyntheticEvent, useMemo } from "react";
import { flushSync } from "react-dom";

import type { Project, Snapshot } from "../../shared/contract";
import { Icon } from "../../shared/icons/Icon";
import { arrange, type PaneId, type Room } from "../../shared/model/paneLayout";
import { itemsOf, type Mode } from "../../shared/model/projectItems";
import { PaneContext } from "../../shared/state/pane";
import {
  activatePane,
  closePane,
  moveDivider,
  useActivePane,
  useDocumentIn,
  useModeIn,
  usePaneLayout,
} from "../../shared/state/workspace";
import { IconButton } from "../../shared/ui";
import { ErrorBoundary } from "../ErrorBoundary";
import { contentsOf } from "./contents";
import { PaneDivider, percent } from "./PaneDivider";

/**
 * The open documents side by side. All panes lie next to each other in the page, however they are nested, because one
 * that moves to another place there would lose its picture and its camera.
 */
export function Panes({ snapshot }: { snapshot: Snapshot }) {
  const layout = usePaneLayout();
  const { panes, dividers } = useMemo(() => arrange(layout), [layout]);
  return (
    <div className="ap-panes">
      {panes.map(({ id, room }) => (
        <section key={id} className="ap-pane" style={placeOf(room)}>
          {panes.length > 1 && <PaneHeader id={id} project={snapshot.project} />}
          <PaneContent id={id} snapshot={snapshot} />
        </section>
      ))}
      {dividers.map(({ split, ...divider }) => (
        <PaneDivider
          key={split}
          {...divider}
          label="Divider between views"
          onMove={(share) => moveDivider(split, share)}
        />
      ))}
    </div>
  );
}

const placeOf = ({ left, top, width, height }: Room): CSSProperties => ({
  left: percent(left),
  top: percent(top),
  width: percent(width),
  height: percent(height),
});

/** Says what a pane shows and which one is active. */
function PaneHeader({ id, project }: { id: PaneId; project: Project }) {
  const document = useDocumentIn(id);
  const mode = useModeIn(id);
  const isActive = useActivePane() === id;
  const name = document ? itemsOf(project, document.type).find((item) => item.id === document.id)?.name : undefined;
  // A part and its drawing often have the same name.
  const subject = document && name !== undefined ? `${document.type} ${name}` : "nothing";
  return (
    <header className="ap-pane-header">
      <button
        type="button"
        className="ap-pane-name"
        title={`View of ${subject}`}
        aria-label={`View of ${subject}`}
        aria-current={isActive}
        onClick={() => activatePane(id)}
      >
        <Icon name={document?.type ?? mode} size={14} />
        <span>{name ?? "Nothing open"}</span>
      </button>
      <IconButton icon="close" label={`Close the view of ${subject}`} onClick={() => closePane(id)} />
    </header>
  );
}

interface PaneContentProps {
  id: PaneId;
  snapshot: Snapshot;
}

/** Stays as it is while a divider is dragged, because only its size changes. */
const PaneContent = memo(function PaneContent({ id, snapshot }: PaneContentProps) {
  const document = useDocumentIn(id);
  const mode = useModeIn(id);
  const isActive = useActivePane() === id;
  const here = useMemo(() => ({ id, isActive }), [id, isActive]);
  const turnHere = (event: SyntheticEvent<HTMLElement>) => {
    if (!isActive) enter(id, event.currentTarget);
  };
  return (
    <div
      className="ap-document"
      onPointerDownCapture={(event) => {
        if (event.button === 0) turnHere(event);
      }}
      // Also reached by the keyboard, for example on the tab of a page.
      onClickCapture={turnHere}
    >
      <PaneContext value={here}>
        <ErrorBoundary key={document?.id} area="The view">
          {(document && contentsOf(snapshot, document)?.main) ?? (
            <p className="ap-nothing">{firstStep(snapshot.project, mode)}</p>
          )}
        </ErrorBoundary>
      </PaneContext>
    </div>
  );
});

/** Done before the press goes on to what it is meant for, which then finds the tools of this pane. */
function enter(pane: PaneId, content: HTMLElement): void {
  const focused = document.activeElement;
  // A field elsewhere sends what was typed when it loses the focus. By then it would be gone with its panel.
  if (focused instanceof HTMLElement && !content.contains(focused)) focused.blur();
  flushSync(() => activatePane(pane));
}

/** What to do in a mode that has no document yet. */
function firstStep({ circuits }: Project, mode: Mode): string {
  switch (mode) {
    case "part":
      return "Add a part with the plus sign on the left to start modelling.";
    case "assembly":
      return "Add an assembly with the plus sign on the left to put parts together.";
    case "drawing":
      return "Add a drawing with the plus sign on the left to put a part or assembly on paper.";
    case "circuit":
      return "Add a circuit with the plus sign on the left to draw a schematic.";
    case "board":
      return circuits.length > 0
        ? "Add a board with the plus sign on the left to lay out a circuit."
        : "A board needs a circuit. Add one under Circuits first.";
  }
}
