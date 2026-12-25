import type { Board, BoardEdit, Caption, Footprint, LayerText, Project } from "../../../shared/contract";
import { PLACE_OF, placedAt } from "../../../shared/model/captions";
import { standingOn } from "./standing";
import { type Footing, standEdits, type Standings } from "./stands";

/** The text as the footprint has it, at the place that it has on the board. */
export function captionOf(footprint: Footprint | undefined, footing: Footing, caption: Caption): LayerText | undefined {
  const own = footprint?.[PLACE_OF[caption]];
  return own && { ...own, place: footing[PLACE_OF[caption]] ?? own.place };
}

/** Finds these texts of many footprints. */
export function captionsOn(project: Project, board: Board, caption: Caption): (footing: Footing) => LayerText | undefined {
  const footprints = new Map(standingOn(project, board).map(({ stand, footprint }) => [stand, footprint]));
  return (footing) => captionOf(footprints.get(footing), footing, caption);
}

/** Shows or hides a text of several footprints, wherever each of them has it. */
export function showEdits(
  standings: Standings,
  caption: Caption,
  textOf: (footing: Footing) => LayerText | undefined,
  isShown: boolean,
): BoardEdit[] {
  return standEdits(standings, (footing) => {
    const place = textOf(footing)?.place;
    return !place || place.hidden !== isShown ? {} : placedAt(caption, { ...place, hidden: !isShown });
  });
}
