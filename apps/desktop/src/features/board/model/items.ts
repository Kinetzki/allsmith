import type {
  Area,
  Board,
  BoardDrawing,
  BoardText,
  Caption,
  Component,
  LayerText,
  LooseFootprint,
  NetName,
  Pad,
  Placement,
  Project,
  Track,
  Via,
} from "../../../shared/contract";
import { captionOf } from "./captions";
import { componentsOn, footprintOf } from "./lookup";
import type { Footing } from "./stands";

/** What can be selected on a board. */
export type BoardItem =
  | { type: "component"; component: Component; placement: Placement | undefined }
  | { type: "loose"; loose: LooseFootprint }
  | CaptionItem
  | { type: "pad"; pad: Pad; component: Component }
  | { type: "loose_pad"; pad: Pad; loose: LooseFootprint }
  | { type: "track"; track: Track }
  | { type: "via"; via: Via }
  | { type: "area"; area: Area }
  | { type: "text"; text: BoardText }
  | { type: "drawing"; drawing: BoardDrawing }
  /** All that is connected. In the picture it is many things, and nothing in it has this name. */
  | { type: "net"; net: NetName };

/** The reference or value that a footprint shows. It can be moved without it. */
export interface CaptionItem {
  type: "caption";
  caption: Caption;
  /** The footprint, as the picture calls it. */
  owner: string;
  /** Has the words. */
  of: Component | LooseFootprint;
  footing: Footing;
  /** Seen from the footprint. */
  text: LayerText;
}

/**
 * Finds what the picture calls by this name, as long as it belongs to the board. Of a net only the app knows whether
 * it is still there.
 */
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
    case "reference":
    case "value":
      return captionOn(project, board, type, path.join(":"));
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
    case "net":
      return { type, net: path.join(":") };
    default:
      return undefined;
  }
}

/** Nothing for a hidden one. As long as a component lies beside the board, its texts are a part of it. */
function captionOn(project: Project, board: Board, caption: Caption, owner: string): CaptionItem | undefined {
  const item = itemOf(project, board, owner);
  if (item?.type !== "component" && item?.type !== "loose") return undefined;
  const [of, footing] = item.type === "loose" ? [item.loose, item.loose] : [item.component, item.placement];
  const text = footing && captionOf(footprintOf(project, of.footprint), footing, caption);
  return text && !text.place.hidden ? { type: "caption", caption, owner, of, footing, text } : undefined;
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
