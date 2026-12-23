import type { DimensionTarget, PartId, Project } from "../../shared/contract";
import { isSameRef, type PickedShape } from "../../shared/state/selection";
import { session } from "../../shared/state/session";
import { bodyTopology, topology } from "../../shared/state/topology";
import type { DocumentRef } from "../../shared/state/workspace";
import type { Pick } from "./renderer/types";
import { resolveSceneBody } from "./scene/sceneBody";
import type { ViewportController } from "./ViewportController";

/** Undefined while picture and topology may differ, so a stale index never becomes a reference. */
export function describePick(
  pick: Pick,
  document: DocumentRef,
  controller: ViewportController,
): PickedShape | undefined {
  const project = session.get().snapshot?.project;
  const owner = project && resolveSceneBody(pick.body, project, document);
  if (!owner || !controller.matches(topology.get().parts[owner.part]?.revision)) return undefined;
  const found = bodyTopology(owner.part, owner.body);
  const info = found?.[pick.kind === "face" ? "faces" : "edges"][pick.index];
  return info && { ...owner, sceneBody: pick.body, kind: pick.kind, index: pick.index, info };
}

/** The same shape after a change. Unchanged while the new topology is still being read. */
export function relocate(shape: PickedShape, document: DocumentRef): PickedShape | undefined {
  const project = session.get().snapshot?.project;
  if (project && shape.instance && partOfInstance(project, document, shape.instance) !== shape.part) return undefined;
  if (!topology.get().parts[shape.part]) return shape;
  const shapes = bodyTopology(shape.part, shape.body)?.[shape.kind === "face" ? "faces" : "edges"] ?? [];
  const index = shapes.findIndex(({ reference }) => isSameRef(reference, shape.info.reference));
  const info = shapes[index];
  if (!info) return undefined;
  return index === shape.index && info === shape.info ? shape : { ...shape, index, info };
}

export const toPick = ({ sceneBody, kind, index }: PickedShape): Pick => ({ body: sceneBody, kind, index });

/** Finds saved references in the shown model, for highlighting what a form already holds. */
export function findTargets(targets: DimensionTarget[], document: DocumentRef): Pick[] {
  const project = session.get().snapshot?.project;
  if (!project) return [];
  return targets.flatMap(({ instance, shape }) => {
    const part = instance ? partOfInstance(project, document, instance) : document.id;
    const bodies = (part && topology.get().parts[part]?.topology.bodies) || [];
    return bodies.flatMap(({ body, faces, edges }) => {
      const candidates = shape.kind === "face" ? faces : edges;
      const index = candidates.findIndex(({ reference }) => isSameRef(reference, shape));
      const id = `${instance ? `${instance}/` : ""}${body.feature}:${body.index}`;
      return index < 0 ? [] : [{ body: id, kind: shape.kind, index }];
    });
  });
}

function partOfInstance(project: Project, document: DocumentRef, id: string): PartId | undefined {
  const assembly = project.assemblies.find((candidate) => candidate.id === document.id);
  return assembly?.instances.find((instance) => instance.id === id)?.part;
}
