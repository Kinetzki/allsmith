import { act, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { fill, submit, tick } from "../../../../test/support/form";
import { readable } from "../../../../test/support/ids";
import { openSample, settle } from "../../../../test/support/open";
import {
  edge,
  edit,
  face,
  input,
  open,
  optionsOf,
  Panel,
  pickPart,
  plate,
  POST,
  POST_SKETCH,
  start,
  steps,
} from "../../../../test/support/partForm";
import { id, IDS } from "../../../dev/sample";
import type { FeatureKind } from "../../../shared/contract";
import { startTask, workspace } from "../../../shared/state/workspace";
import { FORMS, type FormType } from "./definitions";

const CASES: [FormType, () => unknown, FeatureKind][] = [
  [
    "extrude",
    () => {
      fill("Sketch", "Sketch 1");
      fill("Distance", "1/2 in");
      fill("Direction", "Both sides");
      fill("Result", "Cut from a body");
      fill("Body", "Plate");
    },
    { type: "extrude", sketch: IDS.outline, distance: 12.7, direction: "symmetric", operation: { type: "cut", target: plate } },
  ],
  [
    "revolve",
    () => {
      fill("Axis", "Y axis");
      fill("Angle", "180°");
      fill("Result", "New body");
    },
    { type: "revolve", sketch: POST_SKETCH, axis: { type: "y" }, angle: 180, operation: { type: "new_body" } },
  ],
  [
    "sweep",
    () => {
      fill("Profile", "Sketch 1");
      fill("Path", "Sketch 2");
    },
    { type: "sweep", profile: IDS.outline, path: IDS.holeSketch, operation: { type: "join", target: null } },
  ],
  [
    "loft",
    () => {
      fill("Profiles", "Sketch 3");
      fill("Profiles", "Sketch 1");
      tick("Straight sides");
      fill("Result", "Keep the overlap");
    },
    { type: "loft", profiles: [POST_SKETCH, IDS.outline], ruled: true, operation: { type: "intersect", target: null } },
  ],
  [
    "fillet",
    async () => {
      await pickPart("edge", 0);
      await pickPart("edge", 2);
      fill("Radius", "2");
    },
    { type: "fillet", edges: [edge("bottom/0"), edge("upright/0")], radius: 2 },
  ],
  [
    "chamfer",
    async () => {
      await pickPart("edge", 1);
      fill("Distance", "1.5 mm");
    },
    { type: "chamfer", edges: [edge("top/0")], distance: 1.5 },
  ],
  [
    "shell",
    async () => {
      await pickPart("face", 1);
      fill("Thickness", "3");
    },
    { type: "shell", openings: [{ kind: "face", name: `${IDS.plate}/top`, neighbors: [] }], thickness: 3 },
  ],
  [
    "hole",
    () => {
      fill("Points in", "Sketch 2");
      fill("Diameter", "6.6");
      fill("Depth", "To a depth");
      fill("Hole depth", "20");
      fill("Head", "Counterbore");
      fill("Head diameter", "11");
      fill("Head depth", "6");
      fill("Thread", "M6x1");
      fill("Body", "Plate");
    },
    {
      type: "hole",
      sketch: IDS.holeSketch,
      diameter: 6.6,
      depth: { type: "blind", depth: 20 },
      style: { type: "counterbore", diameter: 11, depth: 6 },
      thread: "M6x1",
      target: plate,
    },
  ],
  [
    "text",
    async () => {
      fill("Text", "Ø8");
      await pickPart("face", 1);
      fill("Position X", "-4");
      fill("Alignment", "Begins there");
    },
    {
      type: "text",
      text: "Ø8",
      plane: { type: "face", face: face("top"), offset: 0 },
      operation: { type: "cut", target: null },
      height: 10,
      depth: 0.5,
      reverse: false,
      x: -4,
      y: 0,
      align: "left",
      angle: 0,
    },
  ],
  [
    "thread",
    async () => {
      await pickPart("face", 6);
      fill("Pitch", "1.25");
      tick("Left-handed");
    },
    {
      type: "thread",
      face: { kind: "face", name: `${IDS.hole}/wall/0`, neighbors: [] },
      pitch: 1.25,
      from_end: false,
      left_handed: true,
      play: 0,
    },
  ],
  [
    "linear_pattern",
    () => {
      fill("Repeat", "Hole 1");
      fill("Along", "Sketch 1: line 2, 50\u00a0mm");
      fill("Spacing", "15");
      fill("Count", "5");
    },
    {
      type: "linear_pattern",
      source: IDS.hole,
      axis: { type: "sketch_line", sketch: IDS.outline, line: id(105) },
      spacing: 15,
      count: 5,
    },
  ],
  [
    "circular_pattern",
    async () => {
      fill("Repeat", "Hole 1");
      fill("Around", "An edge");
      await pickPart("edge", 2);
      fill("Total angle", "270");
      fill("Count", "6");
    },
    { type: "circular_pattern", source: IDS.hole, axis: { type: "edge", edge: edge("upright/0") }, angle: 270, count: 6 },
  ],
  [
    "mirror",
    () => {
      fill("Mirror", "Hole 1");
      fill("Offset", "40");
    },
    { type: "mirror", source: IDS.hole, plane: { type: "yz", offset: 40 } },
  ],
  [
    "move_bodies",
    () => {
      tick("Post");
      fill("Along X", "-5");
      fill("Along Z", "12");
    },
    { type: "move_bodies", bodies: [{ feature: POST, index: 0 }], motion: { type: "move", x: -5, y: 0, z: 12 } },
  ],
  [
    "split_body",
    () => {
      fill("Body", "Plate");
      fill("Offset", "6");
      fill("Keep", "The half against the normal");
    },
    { type: "split_body", body: plate, plane: { type: "xy", offset: 6 }, keep: "back" },
  ],
  [
    "boolean",
    () => {
      fill("Body", "Plate");
      tick("Post");
      fill("Result", "Cut from the body");
    },
    { type: "boolean", target: plate, tools: [{ feature: POST, index: 0 }], operation: "cut" },
  ],
];

describe("T-PANEL-02 feature forms", () => {
  it("T-PANEL-02 covers every kind of step that has a form", () => {
    expect(CASES.map(([type]) => type).sort()).toEqual(Object.keys(FORMS).sort());
  });

  it.each(CASES)("T-PANEL-02 adds a step of type %s", async (type, enter, kind) => {
    const fake = await open();
    start(type);
    await enter();
    await submit("Add");
    expect(fake.applied.map(({ commands }) => readable(commands))).toEqual([
      [{ type: "add_feature", part: IDS.bracket, feature: { id: "#1", name: "", kind }, after: null }],
    ]);
    expect(workspace.get().task).toEqual({ type: "none" });
  });

  it.each(CASES)("T-PANEL-02 opens a step of type %s with its parameters and sends them back whole", async (_, __, kind) => {
    const fake = await openSample((project) => {
      project.parts[0]?.features.push(...structuredClone(steps), { id: id(17), name: "Under test", kind });
    });
    render(<Panel />);
    await settle();
    act(() => startTask({ type: "edit_feature", feature: id(17) }));
    await submit("Apply");
    expect(fake.applied.map(({ commands }) => commands)).toEqual([
      [{ type: "edit_feature", part: IDS.bracket, feature: id(17), kind }],
    ]);
  });

  it("T-PANEL-02 inserts a step after another one", async () => {
    const fake = await open();
    start("extrude");
    fill("Insert", "After Plate");
    fill("Sketch", "Sketch 1");
    await submit("Add");
    expect(fake.applied[0]?.commands[0]).toMatchObject({ type: "add_feature", after: IDS.plate });
  });

  it("T-PANEL-02 only offers sketches and bodies that exist before the edited step", async () => {
    await open();
    edit(IDS.plate);
    expect(optionsOf("Sketch")).toEqual(["Sketch 1"]);
  });

  it("T-PANEL-02 does not offer a step its own body", async () => {
    await open();
    edit(POST);
    fill("Result", "Cut from a body");
    expect(optionsOf("Body")).toEqual(["The latest body", "Plate"]);
  });

  it("T-PANEL-02 does not take a round face for a plane", async () => {
    const fake = await open();
    start("mirror");
    fill("Mirror", "Hole 1");
    fill("Across", "Flat face");
    // The plate has six flat faces, then the walls of its holes.
    await pickPart("face", 6);
    expect(screen.getByRole("alert").textContent).toBe("Pick a flat face.");
    await submit("Add");
    expect(fake.applied).toEqual([]);
    await pickPart("face", 1);
    await submit("Add");
    expect(fake.applied[0]?.commands[0]).toMatchObject({
      feature: { kind: { plane: { type: "face", face: { name: `${IDS.plate}/top` } } } },
    });
  });

  it("T-PANEL-02 shows a refused value beside its field and keeps the form", async () => {
    const fake = await open();
    start("extrude");
    fake.refuse("change_apply", {
      code: "INVALID_ARGS",
      message: "invalid value for feature.kind.distance: must be greater than 0",
      details: { field: "feature.kind.distance" },
    });
    fill("Distance", "0");
    await submit("Add");
    const field = screen.getByLabelText("Distance");
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(document.getElementById(field.getAttribute("aria-describedby") ?? "")?.textContent).toBe("Must be greater than 0.");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
    fill("Distance", "4");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  const BORE: [string, string][] = [
    ["Depth", "To a depth"],
    ["Hole depth", "20"],
    ["Head", "Counterbore"],
    ["Head diameter", "11"],
    ["Head depth", "6"],
  ];
  const SINK: [string, string][] = [["Head", "Countersink"], ["Head diameter", "11"]];
  it.each<[string, [string, string][], string]>([
    ["diameter", BORE, "Diameter"],
    ["depth.depth", BORE, "Hole depth"],
    ["style.diameter", BORE, "Head diameter"],
    ["style.depth", BORE, "Head depth"],
    ["style.angle", SINK, "Head angle"],
    ["style", SINK, "Head"],
  ])("T-PANEL-02 shows a refused %s of a hole beside its own number", async (field, entries, label) => {
    const fake = await open();
    start("hole");
    for (const [name, value] of entries) fill(name, value);
    fake.refuse("change_apply", {
      code: "INVALID_ARGS",
      message: `invalid value for feature.kind.${field}: must be larger`,
      details: { field: `feature.kind.${field}` },
    });
    await submit("Add");
    const marked = [...document.querySelectorAll<HTMLInputElement>('[aria-invalid="true"]')];
    expect(marked.map(({ labels }) => labels?.[0]?.textContent)).toEqual([label]);
    expect(screen.getAllByRole("alert").map(({ textContent }) => textContent)).toEqual(["Must be larger."]);
  });

  it("T-PANEL-02 never offers to combine a body with itself", async () => {
    const fake = await open();
    start("boolean");
    tick("Post");
    fill("Body", "Post");
    expect(screen.queryByLabelText("Post")).toBeNull();
    await submit("Add");
    expect(screen.getByRole("alert").textContent).toBe("Choose at least one body.");
    fill("Body", "Plate");
    expect(screen.queryByLabelText("Plate")).toBeNull();
    expect(input("Post").checked).toBe(true);
    await submit("Add");
    const kind = { type: "boolean", target: plate, tools: [{ feature: POST, index: 0 }], operation: "union" };
    expect(fake.applied[0]?.commands).toMatchObject([{ type: "add_feature", feature: { kind } }]);
  });

  it("T-PANEL-02 shows a geometry failure in the form", async () => {
    const fake = await open();
    start("fillet");
    await pickPart("edge", 0);
    fake.refuse("change_apply", { code: "BUILD_FAILED", message: "The radius is too large for this edge." });
    await submit("Add");
    expect(screen.getByRole("alert").textContent).toBe("The radius is too large for this edge.");
    expect(workspace.get().task).toEqual({ type: "add_feature", kind: "fillet" });
  });

  it.each([
    ["fillet", [], ["Pick at least one edge."]],
    ["loft", [], ["Choose at least two sketches."]],
    ["boolean", [], ["Choose a body.", "Choose at least one body."]],
    ["move_bodies", [["Along Y", "far"]], ["Choose at least one body.", "Enter a length."]],
    ["split_body", [], ["Choose a body."]],
    ["circular_pattern", [["Around", "An edge"], ["Count", "2.5"]], ["Choose an axis.", "Enter a whole number."]],
    ["extrude", [["Distance", "10 miles"]], ["Enter a length."]],
    ["hole", [["Depth", "To a depth"], ["Head", "Countersink"]], ["Enter a length.", "Enter a length."]],
    ["hole", [["Head", "Counterbore"]], ["Enter a length.", "Enter a length."]],
    ["hole", [["Head", "Countersink"], ["Head diameter", "11"], ["Head angle", "wide"]], ["Enter an angle."]],
  ] as [FormType, [string, string][], string[]][])("T-PANEL-02 sends nothing while a %s is incomplete", async (type, entries, messages) => {
    const fake = await open();
    start(type);
    for (const [label, value] of entries) fill(label, value);
    await submit("Add");
    expect(screen.getAllByRole("alert").map(({ textContent }) => textContent)).toEqual(messages);
    expect(fake.applied).toEqual([]);
  });

  it("T-PANEL-02 reads bare numbers in the project's unit", async () => {
    const fake = await open("inches");
    start("extrude");
    expect(screen.getByLabelText<HTMLInputElement>("Distance").value).toBe("0.5");
    fill("Distance", "3/4");
    await submit("Add");
    expect(fake.applied[0]?.commands[0]).toMatchObject({ feature: { kind: { distance: 19.05 } } });
  });
});
