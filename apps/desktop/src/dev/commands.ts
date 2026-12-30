import type { ChangedItem, Command, Drawing, DrawingView, Feature, Part, Project, SketchEdit, Sketch } from "../shared/contract";
import { newId } from "../shared/model/ids";
import { changeElectronics } from "./electronics";
import { find, without } from "./lists";
import { editNumbers, followNumbers } from "./numbers";
import { drawnAt } from "./renderSheet";

/** Applies a command the way the document model does, without its checks. Returns what was touched. */
export function applyCommand(project: Project, command: Command): ChangedItem[] {
  switch (command.type) {
    case "rename_project":
      project.name = command.name;
      return [{ type: "project" }];
    case "set_units":
      project.units = command.units;
      return [{ type: "project" }];
    case "edit_numbers":
      return editNumbers(project, command.edits);
    case "add_part":
      project.parts.push({ id: command.id, name: command.name, features: [] });
      return [{ type: "part", id: command.id }];
    case "rename_part":
      find(project.parts, command.part).name = command.name;
      return [{ type: "part", id: command.part }];
    case "delete_part":
      project.parts = without(project.parts, command.part);
      return [{ type: "part", id: command.part }];
    case "duplicate_part": {
      const original = find(project.parts, command.part);
      const copy = copyOf(original, command.id, command.name || `${original.name} copy`);
      project.parts.splice(project.parts.indexOf(original) + 1, 0, copy);
      return [{ type: "part", id: command.id }];
    }
    case "set_part_look": {
      const part = find(project.parts, command.part);
      const { color, material } = command;
      delete part.color;
      delete part.material;
      Object.assign(part, color && { color }, material && { material });
      return [{ type: "part", id: command.part }];
    }
    case "choose_for_export":
      for (const { type, id } of command.items) {
        const item = type === "part" ? find(project.parts, id) : find(project.boards, id);
        if (command.chosen) delete item.left_out_of_export;
        else item.left_out_of_export = true;
      }
      return command.items;
    case "add_feature":
    case "edit_feature":
    case "rename_feature":
    case "delete_feature":
    case "switch_feature":
    case "move_feature":
    case "edit_sketch": {
      const part = find(project.parts, command.part);
      changeSteps(part, command);
      for (const step of part.features) followNumbers(step, project.numbers);
      return [{ type: "part", id: command.part }];
    }
    case "add_assembly":
      project.assemblies.push({ id: command.id, name: command.name, instances: [], joints: [] });
      return [{ type: "assembly", id: command.id }];
    case "rename_assembly":
      find(project.assemblies, command.assembly).name = command.name;
      return [{ type: "assembly", id: command.assembly }];
    case "delete_assembly":
      project.assemblies = without(project.assemblies, command.assembly);
      return [{ type: "assembly", id: command.assembly }];
    case "add_instance":
    case "delete_instance":
    case "place_instance":
    case "exchange_part":
    case "add_joint":
    case "edit_joint":
    case "delete_joint":
      changeAssembly(find(project.assemblies, command.assembly), command);
      return [{ type: "assembly", id: command.assembly }];
    case "add_drawing":
      project.drawings.push({
        id: command.id,
        name: command.name,
        sheet: command.sheet,
        title_block: { title: command.name, number: "", revision: "", author: "", date: "", material: "" },
        views: [],
        dimensions: [],
      });
      return [{ type: "drawing", id: command.id }];
    case "delete_drawing":
      project.drawings = without(project.drawings, command.drawing);
      return [{ type: "drawing", id: command.drawing }];
    case "rename_drawing":
    case "set_sheet":
    case "set_title_block":
    case "add_view":
    case "edit_view":
    case "delete_view":
    case "add_dimension":
    case "edit_dimension":
    case "delete_dimension":
    case "add_note":
    case "edit_note":
    case "delete_note":
    case "set_parts_list":
      changeDrawing(find(project.drawings, command.drawing), command);
      return [{ type: "drawing", id: command.drawing }];
    case "add_circuit":
    case "rename_circuit":
    case "delete_circuit":
    case "edit_circuit":
    case "add_board":
    case "rename_board":
    case "delete_board":
    case "edit_board":
    case "add_symbol":
    case "edit_symbol":
    case "delete_symbol":
    case "edit_symbol":
    case "add_footprint":
    case "edit_footprint":
    case "delete_footprint":
    case "edit_footprint":
    case "add_simulation_model":
    case "rename_simulation_model":
    case "delete_simulation_model":
      return changeElectronics(project, command);
    default:
      // Nothing is missing now, but the app can get a new command before the stand-in does.
      throw new Error(`The stand-in cannot do ${(command as Command).type} yet.`);
  }
}

type Of<T extends Command["type"]> = Extract<Command, { type: T }>;

/** Nothing in it has an ID of the original. */
function copyOf(part: Part, id: string, name: string): Part {
  const ids = new Map([[part.id, id]]);
  const text = JSON.stringify(part).replaceAll(/[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}/g, (old) => {
    const fresh = ids.get(old) ?? newId();
    ids.set(old, fresh);
    return fresh;
  });
  return { ...(JSON.parse(text) as Part), name };
}

const LABELS: Partial<Record<Feature["kind"]["type"], string>> = {
  linear_pattern: "Pattern",
  circular_pattern: "Pattern",
  move_bodies: "Move",
  split_body: "Split",
};

function changeSteps(
  part: Project["parts"][number],
  command: Of<
    "add_feature" | "edit_feature" | "rename_feature" | "delete_feature" | "switch_feature" | "move_feature" | "edit_sketch"
  >,
): void {
  if (command.type === "add_feature") {
    const { feature, after } = command;
    const { type } = feature.kind;
    const label = LABELS[type] ?? `${type.charAt(0).toUpperCase()}${type.slice(1)}`;
    const count = part.features.filter(({ kind }) => kind.type === type).length;
    const position = after ? part.features.findIndex(({ id }) => id === after) + 1 : part.features.length;
    part.features.splice(position, 0, { ...feature, name: feature.name || `${label} ${count + 1}` });
  } else if (command.type === "edit_feature") {
    const step = find(part.features, command.feature);
    step.kind = command.kind;
    setFormulas(step, command.formulas);
  } else if (command.type === "rename_feature") find(part.features, command.feature).name = command.name;
  else if (command.type === "delete_feature") part.features = without(part.features, command.feature);
  else if (command.type === "switch_feature") {
    const step = find(part.features, command.feature);
    if (command.off) step.off = true;
    else delete step.off;
  } else if (command.type === "move_feature") {
    const step = find(part.features, command.feature);
    const others = without(part.features, command.feature);
    const at = command.before ? others.findIndex(({ id }) => id === command.before) : others.length;
    part.features = others.toSpliced(at, 0, step);
  }
  else {
    const step = find(part.features, command.sketch);
    for (const edit of command.edits) {
      if (edit.type === "set_plane") setFormulas(step, edit.formulas);
      if (step.kind.type === "sketch") editSketch(step.kind.sketch, edit);
    }
  }
}

/** Those that are not named stay as they are. */
function setFormulas(step: Feature, formulas: Feature["formulas"]): void {
  if (!formulas) return;
  if (Object.keys(formulas).length > 0) step.formulas = formulas;
  else delete step.formulas;
}

function editSketch(sketch: Sketch, edit: SketchEdit): void {
  switch (edit.type) {
    case "set_plane":
      sketch.plane = edit.plane;
      return;
    case "add_entity":
      sketch.entities.push(edit.entity);
      return;
    case "remove_entity":
      sketch.entities = without(sketch.entities, edit.entity);
      return;
    case "move_point": {
      const { geometry } = find(sketch.entities, edit.point);
      if (geometry.type === "point") geometry.at = edit.to;
      return;
    }
    case "set_circle_radius": {
      const { geometry } = find(sketch.entities, edit.circle);
      if (geometry.type === "circle") geometry.radius = edit.radius;
      return;
    }
    case "reshape":
      find(sketch.entities, edit.entity).geometry = edit.geometry;
      return;
    case "set_construction":
      find(sketch.entities, edit.entity).construction = edit.construction;
      return;
    case "let_go":
      delete find(sketch.entities, edit.entity).follows;
      return;
    case "add_constraint":
      sketch.constraints.push(edit.constraint);
      return;
    case "remove_constraint":
      sketch.constraints = without(sketch.constraints, edit.constraint);
      return;
    case "set_constraint_value": {
      const constraint = find(sketch.constraints, edit.constraint);
      const { rule } = constraint;
      if ("value" in rule) rule.value = edit.value;
      if ("degrees" in rule) rule.degrees = edit.value;
      delete constraint.formula;
      return;
    }
    case "set_constraint_formula":
      find(sketch.constraints, edit.constraint).formula = edit.formula;
  }
}

function changeAssembly(
  assembly: Project["assemblies"][number],
  command: Of<
    "add_instance" | "delete_instance" | "place_instance" | "exchange_part" | "add_joint" | "edit_joint" | "delete_joint"
  >,
): void {
  switch (command.type) {
    case "add_instance":
      assembly.instances.push(command.instance);
      return;
    case "delete_instance":
      assembly.instances = without(assembly.instances, command.instance);
      assembly.joints = assembly.joints.filter(
        ({ parent, child }) => parent.instance !== command.instance && child.instance !== command.instance,
      );
      return;
    case "place_instance": {
      const { placement, grounded } = command;
      Object.assign(find(assembly.instances, command.instance), { placement, grounded });
      return;
    }
    case "exchange_part":
      Object.assign(find(assembly.instances, command.instance), { part: command.part });
      return;
    case "add_joint":
      assembly.joints.push(command.joint);
      return;
    case "edit_joint":
      Object.assign(find(assembly.joints, command.joint.id), command.joint);
      return;
    case "delete_joint":
      assembly.joints = without(assembly.joints, command.joint);
  }
}

function changeDrawing(
  drawing: Drawing,
  command: Extract<Command, { drawing: string }>,
): void {
  switch (command.type) {
    case "rename_drawing":
      drawing.name = command.name;
      return;
    case "set_sheet":
      drawing.sheet = command.sheet;
      return;
    case "set_title_block":
      drawing.title_block = command.title_block;
      return;
    case "add_view":
      drawing.views.push(command.view);
      return;
    case "edit_view":
      editView(drawing, command.view);
      return;
    case "delete_view":
      drawing.views = without(drawing.views, command.view);
      return;
    case "add_dimension":
      drawing.dimensions.push(command.dimension);
      return;
    case "edit_dimension":
      Object.assign(find(drawing.dimensions, command.dimension.id), command.dimension);
      return;
    case "delete_dimension":
      drawing.dimensions = without(drawing.dimensions, command.dimension);
      return;
    case "add_note":
      drawing.notes = [...(drawing.notes ?? []), command.note];
      return;
    case "edit_note":
      drawing.notes = drawing.notes?.map((note) => (note.id === command.note.id ? command.note : note));
      return;
    case "delete_note":
      drawing.notes = without(drawing.notes ?? [], command.note);
      return;
    case "set_parts_list":
      drawing.parts_list = command.shown;
  }
}

/** Views projected from the edited one move along with it. */
function editView(drawing: Drawing, edited: DrawingView): void {
  const from = drawnAt(drawing, find(drawing.views, edited.id));
  drawing.views = drawing.views.map((view) => (view.id === edited.id ? edited : view));
  const to = drawnAt(drawing, edited);
  const move = (parent: string) => {
    for (const follower of drawing.views) {
      if (follower.kind.type !== "projected" || follower.kind.parent !== parent) continue;
      const [x, y] = follower.position;
      follower.position = [x + to[0] - from[0], y + to[1] - from[1]];
      move(follower.id);
    }
  };
  move(edited.id);
}
