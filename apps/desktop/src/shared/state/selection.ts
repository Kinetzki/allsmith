import type { BodyId, DimensionTarget, EdgeInfo, FaceInfo, FeatureId, InstanceId, Member, ShapeKind, ShapeRef } from "../contract";
import { useStoreOfActive } from "./pane";
import { createStore } from "./store";

/** A face or edge of the shown model. */
export interface PickedShape {
  /** The body's id in the scene. */
  sceneBody: string;
  instance: InstanceId | null;
  member: Member;
  body: BodyId;
  kind: ShapeKind;
  /** Position in the body's topology. */
  index: number;
  info: FaceInfo | EdgeInfo;
}

/** What stands somewhere in an assembly. It is selected as a whole, with all its bodies. */
export interface PickedThing {
  instance: InstanceId;
  /** The name that pictures give a component on a board. Nothing for the part or the plate itself. */
  item: string | null;
}

export interface PickedComponent extends PickedThing {
  item: string;
}

/** While one is open, clicks in the viewport go to a form field instead of the selection. */
interface PickRequest {
  owner: string;
  accepts: ShapeKind[];
  prompt: string;
  /** Already chosen shapes, highlighted in the viewport. */
  chosen: DimensionTarget[];
  onPick(shape: PickedShape): void;
}

interface SelectionState {
  shapes: PickedShape[];
  component: PickedComponent | null;
  /** Two things that a check has found together. Both light up. */
  pair: readonly PickedThing[];
  feature: FeatureId | null;
  request: PickRequest | null;
}

const NOTHING = { shapes: [], component: null, pair: [], feature: null };

const AT_REST: SelectionState = { ...NOTHING, request: null };

/** What is selected in the active pane. */
export const selection = createStore(AT_REST);

export const useSelection = <S>(select: (state: SelectionState) => S): S => useStoreOfActive(selection, AT_REST, select);

export const isSameRef = (a: ShapeRef, b: ShapeRef) =>
  a.kind === b.kind &&
  a.name === b.name &&
  a.neighbors.length === b.neighbors.length &&
  a.neighbors.every((name, index) => name === b.neighbors[index]);

const isSameShape = (a: PickedShape, b: PickedShape) =>
  a.sceneBody === b.sceneBody && a.kind === b.kind && a.index === b.index;

/** Every shape name starts with the id of the feature that created it. */
export const featureOf = (reference: ShapeRef): FeatureId => reference.name.split("/", 1)[0] ?? "";

export function clickShape(shape: PickedShape | null, extend: boolean): void {
  const { request, shapes } = selection.get();
  if (request) {
    if (shape && request.accepts.includes(shape.kind)) request.onPick(shape);
    return;
  }
  if (!shape) {
    if (!extend) clearSelection();
    return;
  }
  const others = shapes.filter((other) => !isSameShape(other, shape));
  const wasSelected = others.length < shapes.length;
  if (!extend) selection.set({ ...NOTHING, shapes: [shape], feature: featureOf(shape.info.reference) });
  else selection.set({ shapes: wasSelected ? others : [...shapes, shape], component: null, pair: [] });
}

export const selectFeature = (feature: FeatureId | null) => selection.set({ ...NOTHING, feature });
export const selectComponent = (component: PickedComponent) => selection.set({ ...NOTHING, component });
/** If one of them is a component, it is also the one whose details are shown. */
export const selectPair = (pair: readonly PickedThing[]) =>
  selection.set({ ...NOTHING, pair, component: pair.find(isComponent) ?? null });
export const clearSelection = () => selection.set(NOTHING);

const isComponent = (thing: PickedThing): thing is PickedComponent => thing.item !== null;

export const isSameThing = (a: PickedThing, b: PickedThing | null | undefined) =>
  a.instance === b?.instance && a.item === b.item;

export const requestPicks = (request: PickRequest) => selection.set({ request });

export function stopPicks(owner: string): void {
  if (selection.get().request?.owner === owner) selection.set({ request: null });
}

/** Drops selected things that are gone, for example after an undo. */
export function keepStanding(isThere: (thing: PickedThing) => boolean): void {
  const { component, pair } = selection.get();
  if (component && !isThere(component)) selection.set({ component: null });
  if (!pair.every(isThere)) selection.set({ pair: [] });
}

/** Follows the selected shapes to their new positions after a rebuild. Lost ones are dropped. */
export function relocateShapes(find: (shape: PickedShape) => PickedShape | undefined): void {
  const { shapes } = selection.get();
  const relocated = shapes.map(find);
  if (relocated.every((shape, index) => shape === shapes[index])) return;
  selection.set({ shapes: relocated.filter((shape) => shape !== undefined) });
}
