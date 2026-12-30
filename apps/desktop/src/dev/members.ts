import type { Assembly, BodyTopology, BomRow, EdgeInfo, FaceInfo, Member, Project, ShapeRef } from "../shared/contract";
import { boardAt, memberId, memberName, memberOf, partAt } from "../shared/model/members";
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

/** What an assembly is made of, in the order in which each part or board first appears. */
export function billOf(project: Project, { instances }: Assembly): BomRow[] {
  const known = instances.filter((instance) => partAt(project, instance) ?? boardAt(project, instance));
  return [...new Set(known.map(memberId))].map((id, index) => {
    const same = known.filter((instance) => memberId(instance) === id);
    const member = memberOf(same[0]!);
    return { number: index + 1, ...member, name: memberName(project, member), quantity: same.length };
  });
}
