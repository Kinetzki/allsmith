import type { Area, Board, BoardEdit, BoardTool, BoardWork, NetName, Point, Project, Remark, Track, Via } from "../shared/contract";
import { boxAround } from "../shared/flat/box";
import { isWithin } from "../shared/flat/ring";
import { distance2, middle2 } from "../shared/geometry/vector";
import { newId } from "../shared/model/ids";
import { countsInWords } from "../shared/units/count";
import { classOf, rounded } from "./nets";
import { netOnBoard, padsOn } from "./pads";
import { refusal } from "./refusal";
import { footprintOf, layersOn, onBoard } from "./standing";

/** What a tool does with a board, as edits and in words. */
export type Worked = Omit<BoardWork, "outcome"> & { edits: BoardEdit[] };

type Tool<T extends BoardTool["type"]> = Extract<BoardTool, { type: T }>;
export type CopperTool = Tool<"stitch" | "line_with_vias" | "heat_vias" | "clean_up" | "widen">;

const NOTHING: Worked = { edits: [], done: [], summary: [], left_out: [], to_check: [], not_judged: [] };
const SIZE = { diameter: 0.6, hole: 0.3 };
const HEAT_SIZE = { diameter: 0.5, hole: 0.3 };
/** Between a track and the edge of a via beside it. */
const BESIDE = 0.2;
/** In mm of width for each ampere. The app looks it up in tables. */
const FOR_AMPERE = 0.5;

/** What a tool for copper does with a board. The stand-in knows no rules, so vias land on whatever is there. */
export function copperWork(project: Project, board: Board, tool: CopperTool): Worked {
  switch (tool.type) {
    case "stitch":
      return stitched(project, board, tool);
    case "line_with_vias":
      return lined(board, tool);
    case "heat_vias":
      return heated(project, board, tool);
    case "clean_up":
      return cleanedUp(board, tool);
    case "widen":
      return widened(board, tool);
  }
}

function stitched(project: Project, board: Board, { net, area, spacing }: Tool<"stitch">): Worked {
  const areas = areasOf(board, net);
  if (area !== null && !areas.some(({ id }) => area === `area:${id}`)) throw invalid("area", `is no copper area of ${net}`);
  const outlines = areas.filter(({ id }) => area === null || area === `area:${id}`).map(({ outline }) => outline);
  const box = boxAround(outlines.flat());
  if (!box) return NOTHING;
  const step = spacing ?? 3;
  const [x, y] = middle2(box.min, box.max);
  const [across, down] = [box.max[0] - box.min[0], box.max[1] - box.min[1]].map((side) =>
    stepsWithin((side - SIZE.diameter) / 2, step),
  ) as [number[], number[]];
  const places = down
    .flatMap((row) => across.map((column): Point => [rounded(x + column), rounded(y - row)]))
    .filter((place) => outlines.some((outline) => isWithin(outline, place)));
  const there = [
    ...board.vias.filter((via) => via.net === net).map(({ at }) => at),
    ...padsOn(project, board).filter((pad) => pad.net === net).map(({ at }) => at),
  ];
  const isFree = (place: Point) => there.every((at) => distance2(at, place) >= step - 0.001);
  const taken = places.filter((place) => !isFree(place)).length;
  const has = taken === 1 ? "has" : "have";
  return {
    ...laid(net, places.filter(isFree), SIZE),
    left_out: remarks(taken, countsInWords([[taken, "place"]]), `${has} a via or a pin of ${net} nearby already`),
  };
}

function lined(board: Board, { net, tracks, spacing }: Tool<"line_with_vias">): Worked {
  areasOf(board, net);
  const step = spacing ?? 2;
  const places = tracks.map((name) => trackCalled(board, name)).flatMap(({ from, to, width }) => {
    const [length, middle] = [distance2(from, to), middle2(from, to)];
    const [dx, dy] = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
    const beside = width / 2 + BESIDE + SIZE.diameter / 2;
    return [beside, -beside].flatMap((aside) =>
      stepsWithin(length / 2, step).map((along): Point => [
        rounded(middle[0] + dx * along - dy * aside),
        rounded(middle[1] + dy * along + dx * aside),
      ]),
    );
  });
  return laid(net, places, SIZE);
}

function heated(project: Project, board: Board, { pad }: Tool<"heat_vias">): Worked {
  const net = netOnBoard(project, board, pad);
  if (net === null) throw invalid("pad", "has no net");
  const reason = "draw solder away from it, unless the manufacturer fills them";
  return {
    ...laid(net, [placeOfPad(project, board, pad)], HEAT_SIZE),
    to_check: [{ items: [pad], what: "vias in a pad", reason }],
  };
}

/** Finds tracks that lie on each other from end to end, and nothing else. */
function cleanedUp(board: Board, { nets }: Tool<"clean_up">): Worked {
  const seen = new Set<string>();
  const doubled = board.tracks.filter(({ net, layer, from, to }) => {
    if (nets.length > 0 && !(net && nets.includes(net))) return false;
    const course = [net, layer, ...[from.join(), to.join()].toSorted()].join(" ");
    return seen.has(course) || !seen.add(course);
  });
  if (doubled.length === 0) return { ...NOTHING, summary: ["There was nothing to clean up"] };
  const others = { vias: [], areas: [], texts: [], drawings: [], loose: [] };
  return {
    ...NOTHING,
    edits: [{ type: "delete", tracks: doubled.map(({ id }) => id), ...others }],
    summary: [`${countsInWords([[doubled.length, "doubled track"]])} ${doubled.length === 1 ? "was" : "were"} removed`],
  };
}

function widened(board: Board, { nets, width }: Tool<"widen">): Worked {
  const own = board.tracks.filter(({ net }) => net && nets.includes(net));
  if (own.length === 0) throw invalid("nets", "must have tracks");
  const wanted = ({ net }: Track) => width ?? (classOf(board.rules, net).current ?? 0) * FOR_AMPERE;
  const wider = own.filter((track) => track.width < wanted(track)).map((track) => ({ ...track, width: wanted(track) }));
  const [enough, orMore] = width === null ? ["wide enough for the current", ""] : [`${width} mm wide`, " or wider"];
  if (wider.length === 0) return { ...NOTHING, summary: [`All of the tracks are ${enough}${orMore} already`] };
  return {
    ...NOTHING,
    edits: [{ type: "lay", tracks: wider, vias: [] }],
    done: wider.map(({ id }) => `track:${id}`),
    summary: [`${countsInWords([[wider.length, "track"]])} ${wider.length === 1 ? "is" : "are"} ${enough} now`],
  };
}

function laid(net: NetName, places: Point[], size: Pick<Via, "diameter" | "hole">): Worked {
  if (places.length === 0) return { ...NOTHING, summary: [`No via of ${net} was added`] };
  const vias = places.map((at): Via => ({ id: newId(), net, at, ...size, from: "F.Cu", to: "B.Cu", rings: "all" }));
  return {
    ...NOTHING,
    edits: [{ type: "lay", tracks: [], vias }],
    done: vias.map(({ id }) => `via:${id}`),
    summary: [`${countsInWords([[vias.length, "via"]])} of ${net} ${vias.length === 1 ? "was" : "were"} added`],
  };
}

const remarks = (count: number, what: string, reason: string): Remark[] => (count > 0 ? [{ items: [], what, reason }] : []);

/** The copper areas of a net, which have to lie on two layers. */
function areasOf(board: Board, net: NetName): Area[] {
  const areas = board.areas.filter(({ kind }) => kind.type === "copper" && kind.net === net);
  if (new Set(areas.flatMap(({ layers }) => layersOn(board, layers))).size > 1) return areas;
  throw invalid("net", "has copper areas on fewer than two layers, so vias would join nothing");
}

function trackCalled(board: Board, name: string): Track {
  const track = board.tracks.find(({ id }) => name === `track:${id}`);
  if (!track) throw refusal("NOT_FOUND", `${name} is not on this board`, { what: "track", id: name });
  return track;
}

function placeOfPad(project: Project, board: Board, name: string): Point {
  const [, kind, owner, index] = name.split(":");
  const loose = kind === "loose" ? board.loose.find(({ id }) => id === owner) : undefined;
  const pad = loose && footprintOf(project, loose.footprint)?.pads[Number(index)];
  const at = loose && pad ? onBoard(loose, pad.at) : padsOn(project, board).find(({ item }) => item === name)?.at;
  if (!at) throw refusal("NOT_FOUND", `${name} is not on this board`, { what: "pad", id: name });
  return at;
}

/** All whole steps from the middle that are no further away than this. */
function stepsWithin(reach: number, step: number): number[] {
  const count = Math.floor(reach / step + 0.001);
  return Array.from({ length: 2 * count + 1 }, (_, index) => (index - count) * step);
}

const invalid = (field: string, reason: string) => refusal("INVALID_ARGS", `${field} ${reason}`, { field });
