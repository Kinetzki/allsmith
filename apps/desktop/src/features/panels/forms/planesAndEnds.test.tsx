import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { fill, press, submit, tick } from "../../../../test/support/form";
import { readable } from "../../../../test/support/ids";
import { changeAs } from "../../../../test/support/open";
import { chosen, edge, edit, input, open, optionsOf, pickPart, POST_SKETCH, start } from "../../../../test/support/partForm";
import { id, IDS } from "../../../dev/sample";
import type { Feature, FeatureKind, ShapeRef } from "../../../shared/contract";
import type { FormType } from "./definitions";

const STEP = id(17);
const [BOTTOM, TOP, WALL] = [0, 1, 6];
const face = (name: string): ShapeRef => ({ kind: "face", name: `${IDS.plate}/${name}`, neighbors: [] });
const joined = { type: "join", target: null } as const;

type Fake = Awaited<ReturnType<typeof open>>;

const openWithNumbers = async (...more: Feature[]) => {
  const fake = await open("millimeters", ...more);
  const set = (name: string, formula: string) => ({ type: "set", name, formula }) as const;
  await changeAs(fake, "agent", [{ type: "edit_numbers", edits: [set("wall", "2"), set("gap", "0.5")] }]);
  fake.applied.length = 0;
  return fake;
};

const openStep = async (kind: FeatureKind) => {
  const fake = await open("millimeters", { id: STEP, name: "Under test", kind });
  edit(STEP);
  return fake;
};

const sent = (fake: Fake) =>
  fake.applied.map(({ commands }) => {
    const [command] = readable(commands);
    if (command?.type === "add_feature") return command.feature;
    if (command?.type === "edit_feature") return command;
    throw new Error(`Sent ${command?.type}.`);
  });
const alerts = () => screen.queryAllByRole("alert").map(({ textContent }) => textContent);
/** What the form asks for, from top to bottom. */
const asked = () =>
  [...document.querySelectorAll("form .ui-field, form .ui-checkbox")].map((field) =>
    field.classList.contains("ui-checkbox") ? `[${field.textContent}]` : field.firstElementChild?.textContent,
  );
const picked = (label: string) =>
  within(screen.getByRole("group", { name: label })).queryAllByRole("listitem").map(({ textContent }) => textContent);

describe("T-PANEL-64 where an extrusion ends", () => {
  it("T-PANEL-64 ends at a face that is picked in the view", async () => {
    const fake = await open();
    start("extrude");
    const rest = ["Result", "Body", "Insert"];
    expect(asked()).toEqual(["Sketch", "Ends", "Distance", "Direction", "[Also to the other side]", ...rest]);
    fill("Ends", "At a face");
    expect(asked()).toEqual(["Sketch", "Ends", "Face", "Past the face", "Direction", ...rest]);
    expect(optionsOf("Direction")).toEqual(["Along the normal", "Against the normal"]);
    await pickPart("face", WALL);
    expect(alerts()).toEqual(["Pick a flat face."]);
    await pickPart("face", TOP);
    fill("Past the face", "-2");
    await submit("Add");
    const until = { type: "face", face: face("top"), offset: -2 };
    expect(sent(fake)).toMatchObject([{ kind: { type: "extrude", sketch: POST_SKETCH, until, direction: "normal" } }]);
    expect(sent(fake)[0]?.kind).not.toHaveProperty("distance");
  });

  it("T-PANEL-64 finds the distance again when the end is one after all", async () => {
    const fake = await open();
    start("extrude");
    fill("Distance", "1/2 in");
    fill("Direction", "Both sides");
    fill("Ends", "At a face");
    await submit("Add");
    expect(alerts()).toEqual(["Pick a flat face.", "Choose one of these."]);
    fill("Ends", "After a distance");
    expect([input("Distance").value, chosen("Direction"), alerts()]).toEqual(["12.7", "Both sides", []]);
    await submit("Add");
    const kind = { type: "extrude", sketch: POST_SKETCH, distance: 12.7, direction: "symmetric", operation: joined };
    expect(sent(fake).map(({ kind }) => kind)).toEqual([kind]);
  });

  it("T-PANEL-64 goes through everything, on both sides too", async () => {
    const fake = await open();
    start("extrude");
    fill("Ends", "Through all");
    fill("Direction", "Both sides");
    fill("Result", "Cut from a body");
    expect(asked()).toEqual(["Sketch", "Ends", "Direction", "Result", "Body", "Insert"]);
    await submit("Add");
    const operation = { type: "cut", target: null };
    expect(sent(fake).map(({ kind }) => kind)).toEqual([
      { type: "extrude", sketch: POST_SKETCH, until: { type: "through_all" }, direction: "symmetric", operation },
    ]);
  });

  it("T-PANEL-64 goes to the other side as well, unless both sides are the same", async () => {
    const fake = await open();
    start("extrude");
    tick("Also to the other side");
    await submit("Add");
    expect(alerts()).toEqual(["Enter a length."]);
    fill("Other side", "5");
    fill("Direction", "Both sides");
    expect(asked()).not.toContain("Other side");
    fill("Direction", "Against the normal");
    expect(input("Other side").value).toBe("5");
    await submit("Add");
    const kind = { type: "extrude", sketch: POST_SKETCH, distance: 10, direction: "reverse", other_side: 5, operation: joined };
    expect(sent(fake).map(({ kind }) => kind)).toEqual([kind]);
  });

  it("T-PANEL-64 sends the formulas of the numbers that are asked for, and no others", async () => {
    const fake = await openWithNumbers();
    start("extrude");
    fill("Distance", "= wall * 4");
    tick("Also to the other side");
    fill("Other side", "= wall");
    fill("Ends", "At a face");
    await pickPart("face", TOP);
    fill("Past the face", "= gap");
    await submit("Add");
    expect(sent(fake)).toMatchObject([
      { kind: { until: { face: face("top"), offset: 0.5 } }, formulas: { "until.offset": "gap" } },
    ]);
    expect(Object.keys(sent(fake)[0]?.formulas ?? {})).toEqual(["until.offset"]);

    edit(fake.project.parts[0]?.features.at(-1)?.id ?? "");
    expect(input("Past the face").value).toBe("= gap");
    fill("Ends", "After a distance");
    expect(input("Distance").value).toBe("");
    await submit("Apply");
    expect(alerts()).toEqual(["Enter a length."]);
    fill("Distance", "= wall");
    tick("Also to the other side");
    fill("Other side", "= gap");
    tick("Also to the other side");
    await submit("Apply");
    expect(sent(fake).at(-1)?.kind).toMatchObject({ distance: 2 });
    expect(sent(fake).at(-1)?.kind).not.toHaveProperty("other_side");
    expect(sent(fake).at(-1)?.formulas).toEqual({ distance: "wall" });
  });
});

describe("T-PANEL-64 uneven chamfers and walls outward", () => {
  it("T-PANEL-64 measures the second distance of a chamfer on a face that is picked", async () => {
    const fake = await open();
    start("chamfer");
    await pickPart("edge", 1);
    expect(asked()).toEqual(["Edges", "Distance", "[Two different distances]", "Insert"]);
    tick("Two different distances");
    await submit("Add");
    expect(alerts()).toEqual(["Enter a length.", "Pick a face."]);
    await pickPart("face", TOP);
    fill("Second distance", "3");
    await submit("Add");
    const second = { distance: 3, on: face("top") };
    expect(sent(fake).map(({ kind }) => kind)).toEqual([{ type: "chamfer", edges: [edge("top/0")], distance: 1, second }]);
  });

  it("T-PANEL-64 adds edges to an uneven chamfer, and makes it even again", async () => {
    const second = { distance: 3, on: face("top") };
    const fake = await openStep({ type: "chamfer", edges: [edge("top/0")], distance: 1, second });
    await pickPart("edge", 4);
    await submit("Apply");
    edit(STEP);
    tick("Two different distances");
    await submit("Apply");
    const edges = [edge("top/0"), edge("top/1")];
    expect(sent(fake).map(({ kind }) => kind)).toEqual([
      { type: "chamfer", edges, distance: 1, second },
      { type: "chamfer", edges, distance: 1 },
    ]);
  });

  it("T-PANEL-64 puts the walls of a shell around the body", async () => {
    const fake = await open();
    start("shell");
    await pickPart("face", TOP);
    tick("Walls outward");
    await submit("Add");
    expect(sent(fake).map(({ kind }) => kind)).toEqual([
      { type: "shell", openings: [face("top")], thickness: 2, outward: true },
    ]);
  });
});

describe("T-PANEL-64 planes", () => {
  async function across(plane: string) {
    const fake = await openWithNumbers();
    start("mirror");
    fill("Mirror", "Hole 1");
    fill("Across", plane);
    return { fake, planes: () => sent(fake).map(({ kind }) => kind.type === "mirror" && kind.plane) };
  }

  it("T-PANEL-64 lies at a distance from a face", async () => {
    const { planes } = await across("Flat face");
    await pickPart("face", TOP);
    fill("Offset", "5");
    await submit("Add");
    expect(planes()).toEqual([{ type: "face", face: face("top"), offset: 5 }]);
  });

  it("T-PANEL-64 lies midway between two faces that are picked one after the other", async () => {
    const { planes } = await across("Midway between faces");
    await submit("Add");
    expect(alerts()).toEqual(["Pick a flat face.", "Pick a flat face."]);
    await pickPart("face", BOTTOM);
    await pickPart("face", BOTTOM);
    expect(alerts()).toEqual(["Pick two different faces."]);
    await pickPart("face", TOP);
    expect(alerts()).toEqual([]);
    await submit("Add");
    expect(planes()).toEqual([{ type: "middle", first: face("bottom"), second: face("top"), offset: 0 }]);
  });

  it("T-PANEL-64 is turned from a face around an edge, which are picked one after the other", async () => {
    const { fake, planes } = await across("At an angle");
    expect([chosen("Turn"), chosen("Around"), input("Angle").value]).toEqual(["Right (YZ)", "An edge", "45"]);
    fill("Turn", "Flat face");
    expect(screen.getByRole("button", { name: "Pick an edge" })).toBeTruthy();
    fill("Angle", "wide");
    await submit("Add");
    expect(alerts()).toEqual(["Pick a flat face.", "Choose an axis.", "Enter an angle."]);
    await pickPart("face", TOP);
    await pickPart("edge", 1);
    fill("Angle", "= 15 * wall");
    fill("Offset", "= -gap");
    await submit("Add");
    const from = { type: "face", face: face("top") };
    const around = { type: "edge", edge: edge("top/0") };
    expect(planes()).toEqual([{ type: "turned", from, around, angle: 30, offset: -0.5 }]);
    expect(sent(fake)[0]?.formulas).toEqual({ "plane.angle": "15 * wall", "plane.offset": "-gap" });
  });

  it("T-PANEL-64 is turned around an axis or a line of an earlier sketch", async () => {
    const { planes } = await across("At an angle");
    fill("Around", "X axis");
    fill("Angle", "-90");
    await submit("Add");
    start("mirror");
    fill("Across", "At an angle");
    fill("Around", "Sketch 1: line 1, 80\u00a0mm");
    await submit("Add");
    const line = { type: "sketch_line", sketch: IDS.outline, line: id(104) };
    expect(planes()).toEqual([
      { type: "turned", from: { type: "yz" }, around: { type: "x" }, angle: -90, offset: 0 },
      { type: "turned", from: { type: "yz" }, around: line, angle: 45, offset: 0 },
    ]);
  });

  it("T-PANEL-64 begins with what was chosen for another kind of plane", async () => {
    await across("Flat face");
    await pickPart("face", TOP);
    fill("Offset", "3");
    fill("Across", "Midway between faces");
    expect([picked("First face"), picked("Second face"), input("Offset").value]).toEqual([["Face of Plate"], [], "3"]);
    fill("Across", "At an angle");
    expect([chosen("Turn"), picked("Face")]).toEqual(["Flat face", ["Face of Plate"]]);
    fill("Turn", "Top (XY)");
    fill("Across", "Flat face");
    expect(picked("Face")).toEqual([]);
  });
});

describe("T-PANEL-64 steps that are opened again", () => {
  const top = { type: "face", face: face("top") } as const;
  const KINDS: [string, FeatureKind][] = [
    ["an end at a face", { type: "extrude", sketch: IDS.outline, distance: 0, direction: "reverse", until: { ...top, offset: 1 }, operation: joined }],
    ["an end behind everything", { type: "extrude", sketch: IDS.outline, distance: 0, direction: "normal", until: { type: "through_all" }, operation: { type: "cut", target: null } }],
    ["another side", { type: "extrude", sketch: IDS.outline, distance: 4, direction: "normal", other_side: 2, operation: joined }],
    ["two distances", { type: "chamfer", edges: [edge("top/0")], distance: 1, second: { distance: 2, on: face("top") } }],
    ["walls outward", { type: "shell", openings: [face("top")], thickness: 2, outward: true }],
    ["a plane beside a face", { type: "mirror", source: IDS.hole, plane: { ...top, offset: 2 } }],
    ["a plane between faces", { type: "mirror", source: IDS.hole, plane: { type: "middle", first: face("bottom"), second: face("top"), offset: 1 } }],
    ["a turned plane", { type: "mirror", source: IDS.hole, plane: { type: "turned", from: { type: "xz" }, around: { type: "x" }, angle: 10, offset: 1 } }],
  ];

  it.each(KINDS)("T-PANEL-64 sends back whole what has %s", async (_, kind) => {
    const fake = await openStep(kind);
    await submit("Apply");
    // A distance that says nothing is not sent.
    const { distance, ...others } = { distance: undefined, ...kind };
    expect(sent(fake).map(({ kind }) => kind)).toEqual([{ ...others, ...(distance && { distance }) }]);
  });

  it("T-PANEL-64 lets a formula take an offset that the step leaves out", async () => {
    const kind = { type: "extrude", sketch: IDS.outline, distance: 0, direction: "normal", until: top, operation: joined } as const;
    const fake = await openWithNumbers({ id: STEP, name: "Under test", kind });
    edit(STEP);
    expect(input("Past the face").value).toBe("0");
    fill("Past the face", "= gap");
    await submit("Apply");
    expect(sent(fake)).toMatchObject([{ kind: { until: { ...top, offset: 0.5 } }, formulas: { "until.offset": "gap" } }]);
  });
});

describe("T-PANEL-64 refused values", () => {
  const atFace = async () => {
    fill("Ends", "At a face");
    await pickPart("face", TOP);
  };
  const uneven = async () => {
    await pickPart("edge", 1);
    tick("Two different distances");
    await pickPart("face", TOP);
    fill("Second distance", "3");
  };
  const between = async () => {
    fill("Mirror", "Hole 1");
    fill("Across", "Midway between faces");
    await pickPart("face", BOTTOM);
    await pickPart("face", TOP);
  };
  const turned = () => {
    fill("Mirror", "Hole 1");
    fill("Across", "At an angle");
    fill("Around", "X axis");
  };

  it.each<[FormType, string, () => unknown, string]>([
    ["extrude", "until", () => fill("Ends", "Through all"), "Ends"],
    ["extrude", "until.face", atFace, "Face"],
    ["extrude", "until.offset", atFace, "Past the face"],
    ["extrude", "direction", atFace, "Direction"],
    ["chamfer", "second.distance", uneven, "Second distance"],
    ["chamfer", "second.on", uneven, "Measured on"],
    ["mirror", "plane.second", between, "Second face"],
    ["mirror", "plane.angle", turned, "Angle"],
    ["mirror", "plane.around", turned, "Around"],
    ["mirror", "plane.offset", turned, "Offset"],
  ])("T-PANEL-64 shows in the form of a %s what is wrong with %s beside its field", async (type, field, enter, label) => {
    const fake = await open();
    start(type);
    await enter();
    fake.refuse("change_apply", {
      code: "INVALID_ARGS",
      message: `invalid value for feature.kind.${field}: must be another one`,
      details: { field: `feature.kind.${field}` },
    });
    await submit("Add");
    expect(alerts()).toEqual(["Must be another one."]);
    const place = screen.getByRole("alert").closest(".ui-field");
    expect(place?.firstElementChild?.textContent).toBe(label);
  });

  it("T-PANEL-64 lets the user go on picking edges by pressing their field again", async () => {
    const fake = await open();
    start("chamfer");
    await uneven();
    press("1 edge");
    await pickPart("edge", 4);
    await submit("Add");
    expect(sent(fake)).toMatchObject([{ kind: { edges: [edge("top/0"), edge("top/1")] } }]);
  });
});
