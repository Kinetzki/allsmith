const SIDES: Record<string, string> = { F: "Front", B: "Back" };

const ON_A_SIDE: Record<string, string> = {
  Cu: "copper",
  SilkS: "print",
  Mask: "solder mask",
  Paste: "solder paste",
  CrtYd: "courtyard",
  Fab: "body",
  Adhes: "glue",
};

const SINGLE: Record<string, string> = {
  "Edge.Cuts": "Board edge",
  Margin: "Margin",
  "Dwgs.User": "Drawings",
  "Cmts.User": "Comments",
  "Eco1.User": "Changes 1",
  "Eco2.User": "Changes 2",
};

/** A layer's name for people who do not know KiCad's. */
export function plainName(layer: string): string {
  const [first = "", second = ""] = layer.split(".");
  const side = SIDES[first];
  const kind = ON_A_SIDE[second];
  if (side && kind) return `${side} ${kind}`;
  if (second === "Cu") return `Inner copper ${first.replace("In", "")}`;
  if (first === "User") return `User layer ${second}`;
  return SINGLE[layer] ?? layer;
}

/** With KiCad's name beside it, which agents and board makers use. */
export const layerLabel = (layer: string): string => `${plainName(layer)} · ${layer}`;
