import type { Circuit, CircuitEdit, Point, Project } from "../shared/contract";
import { find, withAll, without } from "./lists";
import { checkNames, pinOf, renameNet } from "./nets";
import { decide } from "./problems";
import { refusal } from "./refusal";
import { asGiven, setValue } from "./simulationModels";

/** Changes a circuit exactly as it is told, where the steps of the drafter only say what is meant. */
export function editCircuit(project: Project, circuit: Circuit, edit: CircuitEdit): void {
  switch (edit.type) {
    case "add_page":
      circuit.pages.push(edit.page);
      return;
    case "add_component":
      circuit.components.push(edit.component);
      return;
    case "set_details": {
      const component = find(circuit.components, edit.component);
      setValue(project, component, edit.details.value);
      Object.assign(component, edit.details);
      return;
    }
    case "set_pins": {
      const { pins } = find(circuit.components, edit.component);
      for (const [number, use] of Object.entries(edit.pins)) {
        if (use) pins[number] = use;
        else delete pins[number];
      }
      return;
    }
    case "draw": {
      const page = find(circuit.pages, edit.page);
      const named = [...edit.labels, ...edit.supplies];
      if (named.some(({ net }) => !net.trim())) {
        throw refusal("INVALID_ARGS", "invalid value for edits[0].net: must not be empty", { field: "edits[0].net" });
      }
      page.wires = withAll(page.wires, edit.wires);
      page.labels = withAll(page.labels, edit.labels);
      page.supplies = withAll(page.supplies, edit.supplies);
      page.texts = withAll(page.texts, edit.texts);
      const places: Point[] = [...edit.labels.map(({ at }) => at), ...edit.supplies.map((supply) => pinOf(project, supply))];
      for (const place of places) checkNames(project, circuit, page, [place]);
      return;
    }
    case "rename_net":
      return renameNet(circuit, edit);
    case "set_simulation":
      for (const id of edit.components) find(circuit.components, id).simulation = asGiven(edit.simulation);
      return;
    case "set_test_setup":
      circuit.test_setups = withAll(circuit.test_setups, [edit.test_setup]);
      return;
    case "delete_test_setup":
      circuit.test_setups = without(circuit.test_setups, edit.test_setup);
      return;
    case "accept_problem":
    case "take_back_accepted":
      return decide(circuit, edit);
    default:
      throw new Error(`The stand-in cannot do ${edit.type} in a circuit yet.`);
  }
}
