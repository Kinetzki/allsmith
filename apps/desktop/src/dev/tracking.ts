import type {
  Board,
  NetClass,
  Point,
  Problem,
  Project,
  Rules,
  Track,
  TrackEnd,
  TrackPreview,
  TrackRequest,
} from "../shared/contract";
import type { Box } from "../shared/flat/box";
import { isSamePlace, snapped } from "../shared/flat/grid";
import { distance2 } from "../shared/geometry/vector";
import { newId } from "../shared/model/ids";
import { find } from "./lists";
import { padsOn } from "./pads";
import { refusal } from "./refusal";
import { layersOn } from "./standing";

/** Copper that ends in here is too close to something. */
export const FORBIDDEN: Box = { min: [30, 10], max: [36, 16] };
/** How far a pad or via reaches around its middle, about. */
const SIZE = 0.4;

/** Somewhere to begin and to end. */
interface Thing extends Pick<TrackEnd, "at"> {
  item: string;
  net: string | null;
  layers: string[];
}

/** A straight piece to the pointer, where the app would lead a track in steps of 45°. */
export function trackTo(project: Project, id: string, request: TrackRequest): TrackPreview {
  const board = find(project.boards, id);
  const copper = layersOn(board, ["*.Cu"]);
  const missing = [request.layer, request.next_layer].find((layer) => layer !== null && !copper.includes(layer));
  if (missing) throw refusal("INVALID_ARGS", `this board has no layer ${missing}`, { field: "layer" });
  const things = thingsOn(project, board);
  const { pointer, grid, reach } = request;
  const near = (place: Point, away: number, layer: string) =>
    things
      .filter(({ at, layers }) => layers.includes(layer) && distance2(at, place) <= away)
      .toSorted((a, b) => distance2(a.at, place) - distance2(b.at, place));
  const free = { at: snapped(pointer, grid), item: null, net: null };

  if (!request.start) {
    const layers = [request.layer, ...copper.filter((layer) => layersOn(board, request.shown).includes(layer))];
    const layer = layers.find((candidate) => near(pointer, reach + SIZE, candidate).length > 0) ?? request.layer;
    const found = near(pointer, reach + SIZE, layer)[0] ?? free;
    const start = { at: found.at, item: found.item };
    return { start, end: start, layer, net: found.net, tracks: [], via: null, problems: [] };
  }

  const { layer } = request;
  const from = near(request.start, 0, layer)[0];
  const isWanted = ({ net }: Thing) => !from?.net || net === from.net;
  const thing = near(pointer, reach + SIZE, layer).find(isWanted);
  const end = thing ?? free;
  const net = from?.net ?? end.net;
  const { track_width, via_diameter: diameter, via_hole: hole } = classOf(board.rules, net);
  const track: Track = { id: newId(), net, layer, width: request.width ?? track_width, from: request.start, to: end.at };
  const isViaNeeded = request.next_layer !== null && request.next_layer !== layer && !thing?.layers.includes(request.next_layer);
  const through = { from: "F.Cu", to: "B.Cu", rings: "all" } as const;
  const via = isViaNeeded ? { id: newId(), net, at: end.at, diameter, hole, ...through } : null;
  const tracks = isSamePlace(track.from, track.to) ? [] : [track];
  const pieces = [...tracks.map((one) => `track:${one.id}`), ...(via ? [`via:${via.id}`] : [])];
  return {
    start: { at: request.start, item: from?.item ?? null },
    end: { at: end.at, item: end.item },
    layer,
    net,
    tracks,
    via,
    problems: isForbidden(end.at) ? pieces.slice(0, 1).map((piece) => tooClose(piece, things, end.at, layer)) : [],
  };
}

const classOf = ({ classes, default: values }: Rules, net: string | null): NetClass =>
  classes.find(({ nets }) => net !== null && nets.includes(net))?.class ?? values;

const isForbidden = ([x, y]: Point): boolean => {
  const { min, max } = FORBIDDEN;
  return x >= min[0] && x <= max[0] && y >= min[1] && y <= max[1];
};

const tooClose = (piece: string, things: Thing[], at: Point, layer: string): Problem => ({
  rule: "clearance",
  title: "Copper too close",
  severity: "error",
  items: [piece, ...things.slice(0, 1).map(({ item }) => item)],
  text: "the track is 0.05 mm away from its neighbour, but 0.2 mm are needed",
  page: null,
  at,
  layer,
  sizes: { measured: 0.05, needed: 0.2 },
  note: null,
});

const thingsOn = (project: Project, board: Board): Thing[] => [
  ...padsOn(project, board),
  ...board.vias.map(({ id, net, at }) => ({ item: `via:${id}`, net, at, layers: layersOn(board, ["*.Cu"]) })),
  ...board.tracks.flatMap(({ id, net, layer, from, to }) =>
    [from, to].map((at) => ({ item: `track:${id}`, net, at, layers: [layer] })),
  ),
];
