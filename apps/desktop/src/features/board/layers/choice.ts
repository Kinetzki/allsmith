import { useMemo } from "react";

import type { Board, BoardId, BoardView, Project } from "../../../shared/contract";
import { createDocumentMemory } from "../../../shared/state/documentMemory";
import { layersOf } from "./stack";

interface LayerChoice {
  /** Only what was switched, so that a layer that is added later starts like all others of its kind. */
  shown: Record<string, boolean>;
  top: string;
  openConnections: boolean;
}

const AT_FIRST: LayerChoice = { shown: {}, top: "F.Cu", openConnections: true };

const isShownAtFirst = (layer: string) => /\.(Cu|SilkS)$/.test(layer) || layer === "Edge.Cuts";

const choices = createDocumentMemory<LayerChoice>();

const change = (board: BoardId, changed: Partial<LayerChoice>) =>
  choices.set(board, { ...(choices.get(board) ?? AT_FIRST), ...changed });

const withLayer = (board: BoardId, layer: string, isShown: boolean) => ({
  shown: { ...choices.get(board)?.shown, [layer]: isShown },
});

export const showLayer = (board: BoardId, layer: string, isShown: boolean) =>
  change(board, withLayer(board, layer, isShown));

/** Nobody wants to see a hidden layer on top, so it is shown as well. */
export const bringToTop = (board: BoardId, layer: string) =>
  change(board, { ...withLayer(board, layer, true), top: layer });

export const showOpenConnections = (board: BoardId, isShown: boolean) => change(board, { openConnections: isShown });

/** All layers of a board, and how the user wants to see them. */
export function useLayers(project: Project, board: Board): { layers: string[]; view: BoardView } {
  const { shown, top, openConnections } = choices.useValue(board.id) ?? AT_FIRST;
  const layers = useMemo(() => layersOf(project, board), [project, board]);
  const view = useMemo(
    () => ({
      layers: layers.filter((layer) => shown[layer] ?? isShownAtFirst(layer)),
      top: layers.includes(top) ? top : AT_FIRST.top,
      open_connections: openConnections,
    }),
    [layers, shown, top, openConnections],
  );
  return { layers, view };
}
