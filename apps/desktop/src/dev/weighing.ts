import type { ModelRef, Project, Weight } from "../shared/contract";
import { add, scale, type Vec3 } from "../shared/geometry/vector";
import { boardAt, partAt } from "../shared/model/members";
import { find } from "./lists";
import { solidsOf } from "./solids";

const UNMOVED: Vec3 = [0, 0, 0];

/** Turned instances are taken as if they were not. */
export function weightIn(project: Project, model: ModelRef): Weight {
  const weight: Weight = { grams: 0, center: null, without_material: [], boards: [] };
  const standing =
    model.type === "part"
      ? [{ part: find(project.parts, model.id), board: undefined, at: UNMOVED }]
      : find(project.assemblies, model.id).instances.map((instance) => ({
          part: partAt(project, instance),
          board: boardAt(project, instance),
          at: instance.placement.translation as Vec3,
        }));
  for (const { part, board, at } of standing) {
    if (board && !weight.boards.includes(board.id)) weight.boards.push(board.id);
    const solids = part ? solidsOf(part) : [];
    if (!part || solids.length === 0) continue;
    if (!part.material) {
      if (!weight.without_material.includes(part.id)) weight.without_material.push(part.id);
      continue;
    }
    for (const { topology } of solids) {
      const grams = topology.volume * part.material.density * 1e-6;
      const share = grams / (weight.grams + grams);
      const center = add(topology.center as Vec3, at);
      weight.center = add(scale(weight.center ?? center, 1 - share), scale(center, share));
      weight.grams += grams;
    }
  }
  return weight;
}
