import type { Board, BoardFigures, HoleFigures, NetFigures, Project, Size } from "../shared/contract";
import { areaOf } from "../shared/flat/box";
import { distance2 } from "../shared/geometry/vector";
import { figuresOf } from "./boardOutline";
import { rounded } from "./nets";
import { padsOn } from "./pads";
import { standingOn, unplacedOn } from "./standing";

/** What there is on a board, in numbers. Its edge and what is cut out of it count as the rectangles around them. */
export function boardInNumbers(project: Project, board: Board): BoardFigures {
  const { tracks, vias } = board;
  const [edge, ...cutouts] = figuresOf(board.outline, project).map(({ extent }) => extent);
  const area = edge && cutouts.reduce((rest, cutout) => rest - areaOf(cutout), areaOf(edge));
  const placed = standingOn(project, board).filter(({ name }) => name.startsWith("component:"));
  const holes = holesOf(project, board);
  return {
    size: edge ? [rounded(edge.max[0] - edge.min[0]), rounded(edge.max[1] - edge.min[1])] : null,
    area: area === undefined ? null : rounded(area),
    copper_layers: board.copper_layers,
    components: {
      front: placed.filter(({ stand }) => stand.side === "front").length,
      back: placed.filter(({ stand }) => stand.side === "back").length,
      without_place: unplacedOn(project, board).length,
      loose: board.loose.length,
    },
    tracks: {
      count: tracks.length,
      length: rounded(tracks.reduce((sum, { from, to }) => sum + distance2(from, to), 0)),
      finest: tracks.length > 0 ? Math.min(...tracks.map(({ width }) => width)) : null,
    },
    vias: vias.length,
    holes,
    nets: netsOf(project, board),
    extra_costs: {
      as_of: "2026-11-10",
      reasons: smallHoles(holes),
      not_judged: "Color, surface finish and board thickness can cost extra too.",
    },
  };
}

function smallHoles(holes: HoleFigures[]): string[] {
  const small = holes.filter(({ size }) => size[0] < 0.3).reduce((sum, { count }) => sum + count, 0);
  return small > 0 ? [`${small} ${small === 1 ? "hole is" : "holes are"} smaller than 0.3 mm.`] : [];
}

function holesOf(project: Project, board: Board): HoleFigures[] {
  const inPads = standingOn(project, board).flatMap(({ footprint }) =>
    (footprint?.pads ?? []).flatMap(({ hole, kind }) => (hole ? [{ size: hole, is_plated: kind !== "hole" }] : [])),
  );
  const inVias = board.vias.map(({ hole }) => ({ size: [hole, hole] satisfies Size, is_plated: true }));
  const kinds = new Map<string, HoleFigures>();
  for (const { size, is_plated } of [...inPads, ...inVias]) {
    const key = `${size.join(" ")} ${is_plated}`;
    kinds.set(key, { size, is_plated, count: (kinds.get(key)?.count ?? 0) + 1 });
  }
  return [...kinds.values()].toSorted((a, b) => a.size[0] - b.size[0] || Number(b.is_plated) - Number(a.is_plated));
}

function netsOf(project: Project, board: Board): NetFigures[] {
  const nets = new Map<string, NetFigures>();
  const add = (net: string | null, more: Partial<NetFigures>) => {
    if (net === null) return;
    const { pads, length, vias, has_areas } = nets.get(net) ?? { pads: 0, length: 0, vias: 0, has_areas: false };
    nets.set(net, {
      net,
      pads: pads + (more.pads ?? 0),
      length: rounded(length + (more.length ?? 0)),
      vias: vias + (more.vias ?? 0),
      has_areas: has_areas || more.has_areas === true,
    });
  };
  const isPlaced = (owner: string) => board.placements.some(({ component }) => owner === `component:${component}`);
  for (const { net, owner } of padsOn(project, board)) if (isPlaced(owner)) add(net, { pads: 1 });
  for (const { pads } of board.loose) for (const net of Object.values(pads)) add(net, { pads: 1 });
  for (const { net, from, to } of board.tracks) add(net, { length: distance2(from, to) });
  for (const { net } of board.vias) add(net, { vias: 1, length: board.thickness });
  for (const { kind } of board.areas) if (kind.type === "copper") add(kind.net, { has_areas: true });
  return [...nets.values()].toSorted((a, b) => (a.net < b.net ? -1 : 1));
}
