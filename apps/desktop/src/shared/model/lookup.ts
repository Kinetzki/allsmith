import type { Assembly, BodyId, Drawing, Feature, FeatureId, InstanceId, Part, Project } from "../contract";
import type { DocumentRef } from "../state/workspace";

export const partOf = (project: Project | null | undefined, document: DocumentRef | null): Part | undefined =>
  document?.type === "part" ? project?.parts.find(({ id }) => id === document.id) : undefined;

export const assemblyOf = (project: Project | null | undefined, document: DocumentRef | null): Assembly | undefined =>
  document?.type === "assembly" ? project?.assemblies.find(({ id }) => id === document.id) : undefined;

export const drawingOf = (project: Project | null | undefined, document: DocumentRef | null): Drawing | undefined =>
  document?.type === "drawing" ? project?.drawings.find(({ id }) => id === document.id) : undefined;

export const featureName = (features: Feature[], id: FeatureId): string =>
  features.find((feature) => feature.id === id)?.name ?? "a deleted step";

export function bodyName(features: Feature[], body: BodyId): string {
  const name = featureName(features, body.feature);
  return body.index === 0 ? name : `${name} (${body.index + 1})`;
}

export function instanceName(project: Project, assembly: Assembly, id: InstanceId): string {
  const instance = assembly.instances.find((candidate) => candidate.id === id);
  if (!instance) return "a removed part";
  return instance.name || (project.parts.find((part) => part.id === instance.part)?.name ?? "a deleted part");
}
