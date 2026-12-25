import type { Footprint, FootprintId, Instance, Project, Transform } from "../shared/contract";
import { id } from "./sample";

/** Above the plate of the bracket, where the pin goes through the board and its connector. */
const PLACE: Transform = { translation: [41, 5, 14], rotation: [0, 0, 0, 1] };
const CONNECTOR_HEIGHT = 8.5;

/**
 * Puts the first board into the sample assembly. Its connector gets a box of known height there and its resistors boxes
 * of unknown height, while everything else has a 3D shape.
 */
export function putBoardOverPin(project: Project): Project {
  const [board] = project.boards;
  if (!board) return project;
  const components = project.circuits.find((circuit) => circuit.id === board.circuit)?.components ?? [];
  const isUsedBy = (footprint: FootprintId, prefix: string) =>
    components.some((component) => component.footprint === footprint && component.reference.startsWith(prefix));
  const prepared = (footprint: Footprint): Footprint => {
    if (isUsedBy(footprint.id, "J")) return { ...footprint, models: [], height: CONNECTOR_HEIGHT };
    return isUsedBy(footprint.id, "R") ? { ...footprint, models: [], height: null } : footprint;
  };
  const instance: Instance = { id: id(34), name: "", board: board.id, grounded: true, placement: PLACE };
  return {
    ...project,
    footprints: project.footprints.map(prepared),
    assemblies: project.assemblies.map((assembly, index) =>
      index === 0 ? { ...assembly, instances: [...assembly.instances, instance] } : assembly,
    ),
  };
}
