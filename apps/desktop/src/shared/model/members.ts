import type { Assembly, AssemblyId, AssemblyState, Board, Instance, InstanceId, Member, Part, Project, Snapshot, Transform } from "../contract";
import { newId } from "./ids";

export const AT_ORIGIN: Transform = { translation: [0, 0, 0], rotation: [0, 0, 0, 1] };

/** One more occurrence of a part or board. Without a name of its own it goes by that of the part or board. */
export const newInstance = (member: Member, grounded: boolean): Instance => ({
  id: newId(),
  name: "",
  ...member,
  grounded,
  placement: AT_ORIGIN,
});

/** Tells one part or board from all others. */
export const memberId = (member: Member): string => ("part" in member ? member.part : member.board);

/** What stands at a place in an assembly, without the place. */
export const memberOf = (member: Member): Member =>
  "part" in member ? { part: member.part } : { board: member.board };

export const instanceIn = (assembly: Assembly | undefined, id: InstanceId | null): Assembly["instances"][number] | undefined =>
  assembly?.instances.find((instance) => instance.id === id);

export const partAt = (project: Project, member: Member | undefined): Part | undefined =>
  member && "part" in member ? project.parts.find(({ id }) => id === member.part) : undefined;

export const boardAt = (project: Project, member: Member | undefined): Board | undefined =>
  member && "board" in member ? project.boards.find(({ id }) => id === member.board) : undefined;

export function memberName(project: Project, member: Member): string {
  if ("part" in member) return partAt(project, member)?.name ?? "a deleted part";
  return boardAt(project, member)?.name ?? "a deleted board";
}

/** Whether there is anything to see at a place in an assembly. Nothing is left of a deleted part or board. */
export const hasBody = (instance: InstanceId, state: AssemblyState | undefined): boolean =>
  !state || !(state.missing_parts.includes(instance) || instance in state.without_body);

/** How many parts and boards of an assembly can be seen. A part without a body is not among them. */
export function countSeen({ project, parts, assemblies }: Snapshot, assembly: AssemblyId): number {
  const isSeen = (instance: Instance) =>
    hasBody(instance.id, assemblies[assembly]) && !("part" in instance && parts[instance.part]?.bodies.length === 0);
  return project.assemblies.find(({ id }) => id === assembly)?.instances.filter(isSeen).length ?? 0;
}
