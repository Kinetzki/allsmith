import type {
  Area,
  Board,
  BoardDrawing,
  BoardText,
  Component,
  LooseFootprint,
  Pad,
  Placement,
  Project,
  Track,
  Via,
} from "../../../shared/contract";
import { componentsOn, footprintOf } from "./lookup";

/** What can be pointed at on a board. */
export type BoardItem =
  | { type: "component"; component: Component; placement: Placement | undefined }
  | { type: "loose"; loose: LooseFootprint }
  | { type: "pad"; pad: Pad; component: Component }
  | { type: "loose_pad"; pad: Pad; loose: LooseFootprint }
  | { type: "track"; track: Track }
  | { type: "via"; via: Via }
  | { type: "area"; area: Area }
  | { type: "text"; text: BoardText }
  | { type: "drawing"; drawing: BoardDrawing };

/** Finds what the picture calls by this name, as long as it belongs to the board. */
export function itemOf(project: Project, board: Board, name: string): BoardItem | undefined {
  const [type, ...path] = name.split(":");
  const [id] = path;
  const isMeant = (item: { id: string }) => item.id === id;
  switch (type) {
    case "component": {
      const component = componentsOn(project, board).find(isMeant);
      const placement = board.placements.find((place) => place.component === id);
      return component && { type, component, placement };
    }
    case "loose": {
      const loose = board.loose.find(isMeant);
      return loose && { type, loose };
    }
    case "pad":
      return padOf(project, board, path);
    case "track": {
      const track = board.tracks.find(isMeant);
      return track && { type, track };
    }
    case "via": {
      const via = board.vias.find(isMeant);
      return via && { type, via };
    }
    case "area": {
      const area = board.areas.find(isMeant);
      return area && { type, area };
    }
    case "text": {
      const text = board.texts.find(isMeant);
      return text && { type, text };
    }
    case "drawing": {
      const drawing = board.drawings.find(isMeant);
      return drawing && { type, drawing };
    }
    default:
      return undefined;
  }
}

/** Pads have no id. They are counted from 0, because several can share a number. */
function padOf(project: Project, board: Board, [kind, id, index]: string[]): BoardItem | undefined {
  const isOwner = (owner: { id: string }) => owner.id === id;
  const padAt = (footprint: string | null) => footprintOf(project, footprint)?.pads[Number(index)];
  if (kind === "loose") {
    const loose = board.loose.find(isOwner);
    const pad = loose && padAt(loose.footprint);
    return pad && { type: "loose_pad", pad, loose };
  }
  const component = componentsOn(project, board).find(isOwner);
  const pad = component && padAt(component.footprint);
  return pad && { type: "pad", pad, component };
}
