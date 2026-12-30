import type { Assembly, BodyTopology, BomRow, EdgeInfo, FaceInfo, Member, Project, ShapeRef } from "../shared/contract";
import { memberId } from "../shared/model/members";
import { bodiesOfBoard, obstacleOf } from "./boardBodies";
import { find } from "./lists";
import { refusal } from "./refusal";
import { solidsOf } from "./solids";

/** Faces and edges to join at. A board only has those of its plate. */
export function topologyOf(project: Project, of: Member, loading: ReadonlySet<string>): BodyTopology[] {
  if ("part" in of) return solidsOf(find(project.parts, of.part)).map(({ topology }) => topology);
  const board = find(project.boards, of.board);
  const obstacle = obstacleOf(project, board);
  if (obstacle) throw refusal("NOT_FOUND", obstacle);
  const plates = bodiesOfBoard(project, board, loading).filter(({ component }) => !component);
  return plates.map(({ solid }) => solid.topology);
}

export type ShapeInfo = FaceInfo | EdgeInfo;

/** All faces and edges of a part or board. */
export const shapesOf = (project: Project, of: Member, loading: ReadonlySet<string>): ShapeInfo[] =>
  topologyOf(project, of, loading).flatMap(({ faces, edges }) => [...faces, ...edges]);

export const shapeIn = (shapes: ShapeInfo[], { kind, name }: ShapeRef): ShapeInfo | undefined =>
  shapes.find(({ reference }) => reference.kind === kind && reference.name === name);

/** How often an assembly has each part and board. */
export function billOf({ parts, boards }: Project, { instances }: Assembly): BomRow[] {
  const quantity = (id: string) => instances.filter((instance) => memberId(instance) === id).length;
  const rows: BomRow[] = [
    ...parts.map(({ id, name }) => ({ part: id, name, quantity: quantity(id) })),
    ...boards.map(({ id, name }) => ({ board: id, name, quantity: quantity(id) })),
  ];
  return rows.filter((row) => row.quantity > 0);
}
