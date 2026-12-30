import type { DimensionTarget, InstanceId, Member } from "../../shared/contract";
import { componentOn } from "../../shared/model/boardComponents";
import { assemblyOf } from "../../shared/model/lookup";
import { boardAt, hasBody, instanceIn, memberId, memberOf } from "../../shared/model/members";
import type { Highlight, Pick } from "../../shared/renderer/types";
import { isSameRef, type PickedComponent, type PickedShape, type PickedThing } from "../../shared/state/selection";
import { session } from "../../shared/state/session";
import { bodyTopology, topologyOf } from "../../shared/state/topology";
import type { DocumentRef } from "../../shared/state/workspace";
import { isOnBoard, resolveSceneBody, startOfBodies } from "./scene/sceneBody";
import type { ViewportController } from "./ViewportController";

/** Undefined while picture and topology may differ, so a stale index never becomes a reference. */
export function describePick(
  pick: Pick,
  document: DocumentRef,
  controller: ViewportController,
): PickedShape | PickedComponent | undefined {
  const project = session.get().snapshot?.project;
  const owner = project && resolveSceneBody(pick.body, project, document);
  if (!owner) return undefined;
  if ("item" in owner) return isStillThere(owner, document) ? owner : undefined;
  if (!controller.matches(topologyOf(owner.member)?.revision)) return undefined;
  const found = bodyTopology(owner.member, owner.body);
  const info = found?.[pick.kind === "face" ? "faces" : "edges"][pick.index];
  return info && { ...owner, sceneBody: pick.body, kind: pick.kind, index: pick.index, info };
}

/** Whether the project still has this part or board at this place, or this component on the board there. */
export function isStillThere({ instance, item }: PickedThing, document: DocumentRef): boolean {
  const project = session.get().snapshot?.project;
  const member = memberAt(document, instance);
  if (!project || !member) return false;
  if (item === null) return true;
  const board = boardAt(project, member);
  return board !== undefined && componentOn(project, board, item) !== undefined;
}

/** The same shape after a change. Unchanged while the new topology is still being read. */
export function relocate(shape: PickedShape, document: DocumentRef): PickedShape | undefined {
  if (shape.instance) {
    const member = memberAt(document, shape.instance);
    if (!member || memberId(member) !== memberId(shape.member)) return undefined;
  }
  if (!topologyOf(shape.member)) return shape;
  const shapes = bodyTopology(shape.member, shape.body)?.[shape.kind === "face" ? "faces" : "edges"] ?? [];
  const index = shapes.findIndex(({ reference }) => isSameRef(reference, shape.info.reference));
  const info = shapes[index];
  if (!info) return undefined;
  return index === shape.index && info === shape.info ? shape : { ...shape, index, info };
}

export const toPick = ({ sceneBody, kind, index }: PickedShape): Pick => ({ body: sceneBody, kind, index });

const wholeBody = (body: string): Highlight => ({ body, kind: "body", index: 0 });

/** Of a board that is meant itself, only the plate lights up. */
export const bodiesOf = (thing: PickedThing, controller: ViewportController): Highlight[] =>
  controller
    .bodiesOf(startOfBodies(thing))
    .filter((body) => thing.item !== null || !isOnBoard(body))
    .map(wholeBody);

/** What a click would select there: a component as a whole, otherwise the shape. */
export const reachOf = (pick: Pick): Highlight => (isOnBoard(pick.body) ? wholeBody(pick.body) : pick);

/** Finds saved references in the shown model, for highlighting what a form already holds. */
export function findTargets(targets: DimensionTarget[], document: DocumentRef): Pick[] {
  return targets.flatMap(({ instance, shape }) => {
    const member = instance ? memberAt(document, instance) : { part: document.id };
    const bodies = (member && topologyOf(member)?.topology.bodies) || [];
    return bodies.flatMap(({ body, faces, edges }) => {
      const candidates = shape.kind === "face" ? faces : edges;
      const index = candidates.findIndex(({ reference }) => isSameRef(reference, shape));
      const id = `${instance ? `${instance}/` : ""}${body.feature}:${body.index}`;
      return index < 0 ? [] : [{ body: id, kind: shape.kind, index }];
    });
  });
}

/** What stands at this place of the open assembly, as long as there is something to see. */
function memberAt(document: DocumentRef, instance: InstanceId): Member | undefined {
  const { snapshot } = session.get();
  if (!snapshot || !hasBody(instance, snapshot.assemblies[document.id])) return undefined;
  const found = instanceIn(assemblyOf(snapshot.project, document), instance);
  return found && memberOf(found);
}
