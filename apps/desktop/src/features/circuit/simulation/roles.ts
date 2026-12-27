import type { Component, Project, SimulatedPart, SimulationModel } from "../../../shared/contract";
import { formatQuantity } from "../../../shared/units/quantity";
import { symbolOf } from "../model/items";

/** Of symbols whose components have a value that says all about them (A304). */
const PREFIXES = ["R", "C", "L"];

/** What to call it when nobody has chosen how the component is simulated. Nothing until the app has said it. */
export function usualName(project: Project, component: Component, part: SimulatedPart | undefined): string {
  const { simulation, fitted, symbol } = component;
  // As long as something is chosen, the app does not say how it would be without.
  if (simulation || !fitted) {
    return PREFIXES.includes(symbolOf(project, symbol)?.prefix ?? "") ? "From its value" : "No simulation model";
  }
  switch (part?.role) {
    case "value":
      return "From its value";
    case "left_out":
      return part.reason === "value_unreadable" ? "From its value" : "No simulation model";
    case "nothing_to_simulate":
      return "Nothing to simulate";
    default:
      return "";
  }
}

/** Where its behaviour comes from, or why simulations go without the component. */
export function reasonOf(
  { simulation_models }: Project,
  { simulation, fitted }: Component,
  part: SimulatedPart | undefined,
): string | undefined {
  if (!fitted) return "Not fitted, so simulations go without it.";
  if (simulation?.type === "left_out") return "Simulations go without it.";
  if (simulation) {
    const model = simulation_models.find(({ id }) => id === simulation.model);
    return model ? originOf(model) : "Missing in this project, so simulations go without it.";
  }
  switch (part?.role) {
    case "value":
      return formatQuantity(part.value, part.unit);
    case "left_out":
      return part.reason === "value_unreadable"
        ? "Its value cannot be read, so simulations go without it. Write it such as 4k7, 100n or 10uF/25V."
        : "Simulations go without it.";
    case "nothing_to_simulate":
      return "Connectors, test points and mounting holes take no part in simulations.";
    default:
      return undefined;
  }
}

function originOf({ behavior }: SimulationModel): string {
  switch (behavior.origin) {
    case "data_sheet":
      return "From the values of a data sheet.";
    case "generic":
      return "Generic: it behaves like any part of its kind.";
    case "file":
      return behavior.file ? `From the file ${behavior.file}.` : "From a text that somebody has typed.";
  }
}
