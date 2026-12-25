import type { Board, BoardEdit, Project } from "../../../shared/contract";
import { placedAt } from "../../../shared/model/captions";
import { itemOf } from "./items";
import { standEdits, standingsAmong } from "./stands";

const LISTS = { track: "tracks", via: "vias", area: "areas", text: "texts", drawing: "drawings", loose: "loose" } as const;

type Deleted = Extract<BoardEdit, { type: "delete" }>;

/**
 * Components are only taken off the board, because they belong to the circuit, and their texts are hidden. Everything
 * else is deleted.
 */
export function removal(project: Project, board: Board, names: string[]): { edits: BoardEdit[]; label: string } {
  const components: string[] = [];
  const deleted: Deleted = { type: "delete", tracks: [], vias: [], areas: [], texts: [], drawings: [], loose: [] };
  let isDeleting = false;
  for (const name of names) {
    const [type = "", id = ""] = name.split(":");
    if (type === "component") components.push(id);
    else if (isListed(type)) {
      deleted[LISTS[type]].push(id);
      isDeleting = true;
    }
  }
  const hidden = hiding(project, board, names);
  return {
    edits: [
      ...(components.length > 0 ? [{ type: "take_off", components } as const] : []),
      ...(isDeleting ? [deleted] : []),
      ...hidden,
    ],
    label: isDeleting || hidden.length > 0 ? "Delete" : "Take off the board",
  };
}

/** Both texts of one footprint are one edit, because each edit replaces all that the board keeps of it. */
function hiding(project: Project, board: Board, names: string[]): BoardEdit[] {
  const captions = names.flatMap((name) => {
    const item = itemOf(project, board, name);
    return item?.type === "caption" ? item : [];
  });
  return standEdits(standingsAmong(board, captions.map(({ owner }) => owner)), (footing) => {
    const own = captions.filter((item) => item.footing === footing);
    const places = own.map(({ caption, text }) => placedAt(caption, { ...text.place, hidden: true }));
    return Object.assign({}, ...places);
  });
}

const isListed = (type: string): type is keyof typeof LISTS => type in LISTS;
