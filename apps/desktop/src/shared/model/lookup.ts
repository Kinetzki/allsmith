import type { Assembly, Board, BodyId, Circuit, Drawing, Feature, FeatureId, InstanceId, LibraryItem, Part, Project } from "../contract";
import type { DocumentRef } from "../state/workspace";
import { instanceIn, memberName } from "./members";

export const partOf = (project: Project | null | undefined, document: DocumentRef | null): Part | undefined =>
  document?.type === "part" ? project?.parts.find(({ id }) => id === document.id) : undefined;

export const assemblyOf = (project: Project | null | undefined, document: DocumentRef | null): Assembly | undefined =>
  document?.type === "assembly" ? project?.assemblies.find(({ id }) => id === document.id) : undefined;

export const drawingOf = (project: Project | null | undefined, document: DocumentRef | null): Drawing | undefined =>
  document?.type === "drawing" ? project?.drawings.find(({ id }) => id === document.id) : undefined;

export const circuitOf = (project: Project | null | undefined, document: DocumentRef | null): Circuit | undefined =>
  document?.type === "circuit" ? project?.circuits.find(({ id }) => id === document.id) : undefined;

export const boardOf = (project: Project | null | undefined, document: DocumentRef | null): Board | undefined =>
  document?.type === "board" ? project?.boards.find(({ id }) => id === document.id) : undefined;

/** A symbol or footprint, as the project has it. */
export function partCopyOf(project: Project | null | undefined, document: DocumentRef | null): LibraryItem | undefined {
  const symbol = document?.type === "symbol" && project?.symbols.find(({ id }) => id === document.id);
  if (symbol) return { type: "symbol", symbol };
  const footprint = document?.type === "footprint" && project?.footprints.find(({ id }) => id === document.id);
  return footprint ? { type: "footprint", footprint } : undefined;
}

export const featureName = (features: Feature[], id: FeatureId): string =>
  features.find((feature) => feature.id === id)?.name ?? "a deleted step";

export function bodyName(features: Feature[], body: BodyId): string {
  const name = featureName(features, body.feature);
  return body.index === 0 ? name : `${name} (${body.index + 1})`;
}

export function instanceName(project: Project, assembly: Assembly, id: InstanceId): string {
  const instance = instanceIn(assembly, id);
  if (!instance) return "a removed part";
  return instance.name || memberName(project, instance);
}
