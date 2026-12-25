import type { BoardEdit } from "../../../shared/contract";

const LISTS = { track: "tracks", via: "vias", area: "areas", text: "texts", drawing: "drawings", loose: "loose" } as const;

type Deleted = Extract<BoardEdit, { type: "delete" }>;

/** Components are only taken off the board, because they belong to the circuit. Everything else is deleted. */
export function removal(names: string[]): { edits: BoardEdit[]; label: string } {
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
  return {
    edits: [...(components.length > 0 ? [{ type: "take_off", components } as const] : []), ...(isDeleting ? [deleted] : [])],
    label: isDeleting ? "Delete" : "Take off the board",
  };
}

const isListed = (type: string): type is keyof typeof LISTS => type in LISTS;
