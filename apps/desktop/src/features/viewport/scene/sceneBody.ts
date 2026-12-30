import type { BodyId, InstanceId, Member, Project, Snapshot } from "../../../shared/contract";
import { assemblyOf } from "../../../shared/model/lookup";
import { hasBody, instanceIn, memberId, memberOf } from "../../../shared/model/members";
import { bodiesOfInstance } from "../../../shared/state/hiding";
import type { PickedComponent, PickedThing } from "../../../shared/state/selection";
import type { DocumentRef } from "../../../shared/state/workspace";

/** Something with faces and edges of its own: a body of a part, or the plate of a board. */
interface OwnBody {
  member: Member;
  instance: InstanceId | null;
  body: BodyId;
}

const SCENE_ID = /^(?:([^/:]+)\/)?(?:(component|loose):)?([^/:]+):(\d+)$/;

/**
 * Reads `<feature>:<index>`, or `<instance>/<feature>:<index>` in an assembly, where a board stands in place of the
 * feature for its plate. What lies on a board is called `<instance>/component:<id>:<index>`, or `loose` instead.
 */
export function resolveSceneBody(
  id: string,
  project: Project,
  document: DocumentRef,
): OwnBody | PickedComponent | undefined {
  const [, instance, kind, owner = "", index] = SCENE_ID.exec(id) ?? [];
  if (index === undefined) return undefined;
  const body: BodyId = { feature: owner, index: Number(index) };
  if (document.type === "part") return kind ? undefined : { member: { part: document.id }, instance: null, body };
  const member = instance && instanceIn(assemblyOf(project, document), instance);
  if (!member) return undefined;
  if (kind) return { instance, item: `${kind}:${owner}` };
  return { member: memberOf(member), instance, body };
}

export const isOnBoard = (id: string): boolean => /\/(component|loose):/.test(id);

/** What the picture calls the bodies of a thing starts like this. With a board come the components on it. */
export const startOfBodies = ({ instance, item }: PickedThing): string =>
  `${bodiesOfInstance(instance)}${item === null ? "" : `${item}:`}`;

/** The component of a board by itself that a body belongs to, as the flat picture calls it. Nothing for the plate. */
export function componentOfBody(id: string): string | undefined {
  const [, instance, kind, owner] = SCENE_ID.exec(id) ?? [];
  return instance === undefined && kind ? `${kind}:${owner}` : undefined;
}

/** The parts and boards in a document that have something to pick. */
export function shownMembers({ project, assemblies }: Snapshot, document: DocumentRef): Member[] {
  if (document.type === "part") return [{ part: document.id }];
  const instances = assemblyOf(project, document)?.instances ?? [];
  const shown = instances.filter(({ id }) => hasBody(id, assemblies[document.id]));
  return [...new Map(shown.map((instance) => [memberId(instance), memberOf(instance)])).values()];
}
