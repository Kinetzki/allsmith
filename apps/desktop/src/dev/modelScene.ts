import type { Project, SceneWay, ShownModel } from "../shared/contract";
import { bodiesIn } from "./assemblyBodies";
import { bodiesOfBoard } from "./boardBodies";
import { encodeSceneChanges, type PlacedSolid } from "./encodeScene";
import { find } from "./lists";
import { solidsOf } from "./solids";

/** In millimetres, between one instance and the next one. */
const APART = 30;

/**
 * The bodies of a model that are not known yet, as the app sends them to the 3D view. `loading` are the footprints whose
 * 3D shapes are not read yet. An `isExploded` assembly comes with the ways of its instances.
 */
export function modelScene(
  project: Project,
  revision: number,
  model: ShownModel,
  known: Record<string, string>,
  loading: ReadonlySet<string>,
  isExploded: boolean,
): ArrayBuffer {
  const scene = bodiesOf(project, model, loading).map((body) => ({ ...body, hash: hashOf(body) }));
  const bodies = scene.map(({ id, hash }) => ({ id, hash }));
  const header = { revision, bodies, ways: isExploded ? waysOf(project, model) : [] };
  return encodeSceneChanges(header, scene.filter(({ id, hash }) => known[id] !== hash));
}

/** One above the other, as they are listed. The app itself looks at how they lie on each other. */
function waysOf(project: Project, model: ShownModel): SceneWay[] {
  if (model.type !== "assembly") return [];
  const { instances } = find(project.assemblies, model.id);
  return instances.map(({ id }, index) => ({ beginning: `${id}/`, way: [0, 0, index * APART] }));
}

function bodiesOf(project: Project, model: ShownModel, loading: ReadonlySet<string>): PlacedSolid[] {
  if (model.type === "assembly") {
    const bodies = bodiesIn(project, find(project.assemblies, model.id), loading);
    return bodies.map(({ instance, name, ...body }) => ({ id: `${instance}/${name}`, ...body }));
  }
  if (model.type === "board") {
    const bodies = bodiesOfBoard(project, find(project.boards, model.id), loading);
    return bodies.map(({ name, solid, color }) => ({ id: name, solid, color, placement: undefined }));
  }
  return solidsOf(find(project.parts, model.id)).map((solid) => {
    const { feature, index } = solid.topology.body;
    return { id: `${feature}:${index}`, solid, placement: undefined };
  });
}

function hashOf({ solid, placement, color }: PlacedSolid): string {
  const text = JSON.stringify([solid.positions, placement, color]);
  let hash = 0;
  for (let index = 0; index < text.length; index += 1) hash = (hash * 31 + text.charCodeAt(index)) | 0;
  return String(hash);
}
