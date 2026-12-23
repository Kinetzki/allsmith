import type { Assembly, BodyId, InstanceId, PartId, Project } from "../../../shared/contract";
import type { DocumentRef } from "../../../shared/state/workspace";

interface SceneBodyRef {
  part: PartId;
  instance: InstanceId | null;
  body: BodyId;
}

const SCENE_ID = /^(?:([^/:]+)\/)?([^/:]+):(\d+)$/;

/** Reads `<feature>:<index>`, or `<instance>/<feature>:<index>` in an assembly. */
export function resolveSceneBody(id: string, project: Project, document: DocumentRef): SceneBodyRef | undefined {
  const match = SCENE_ID.exec(id);
  if (!match) return undefined;
  const [, instance, feature = "", index] = match;
  const body: BodyId = { feature, index: Number(index) };
  if (document.type === "part") return { part: document.id, instance: null, body };
  const assembly = project.assemblies.find((candidate) => candidate.id === document.id);
  const part = assembly?.instances.find((candidate) => candidate.id === instance)?.part;
  return part && instance ? { part, instance, body } : undefined;
}

/** The parts whose faces and edges can be picked in a document. */
export function shownParts(project: Project, document: DocumentRef): PartId[] {
  if (document.type === "part") return [document.id];
  const assembly: Assembly | undefined = project.assemblies.find(({ id }) => id === document.id);
  return [...new Set(assembly?.instances.map(({ part }) => part))];
}
