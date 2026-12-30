import { act, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { fill, press, submit, tick } from "../../../../test/support/form";
import { openSample, settle } from "../../../../test/support/open";
import {
  alerts,
  asked,
  chosen,
  edge,
  edit,
  face,
  input,
  open,
  openStep,
  openWithNumbers,
  optionsOf,
  Panel,
  pickPart,
  plate,
  POST,
  sent,
  start,
  STEP,
} from "../../../../test/support/partForm";
import { id, IDS } from "../../../dev/sample";
import type { BodyId, FeatureKind } from "../../../shared/contract";
import { useSession } from "../../../shared/state/session";
import type { FormType } from "./definitions";
import { FeatureToolbar } from "./FeatureToolbar";

const TOP = 1;
const post: BodyId = { feature: POST, index: 0 };
const GRID = "In a second direction too";
const COPIES = "Keep the original and make copies";

const kinds = (fake: Awaited<ReturnType<typeof open>>) => sent(fake).map(({ kind }) => kind);

async function openWithout(...ids: string[]) {
  const fake = await openSample((project) => {
    for (const part of project.parts) part.features = part.features.filter((step) => !ids.includes(step.id));
  });
  render(<Panel />);
  await settle();
  return fake;
}

describe("T-PANEL-65 steps that are repeated together", () => {
  it("T-PANEL-65 repeats several steps that are picked in the list", async () => {
    const fake = await open();
    start("linear_pattern");
    expect([chosen("Repeat"), optionsOf("Together with")]).toEqual(["Post", ["Add a step…", "Plate", "Hole 1"]]);
    fill("Repeat", "Plate");
    fill("Together with", "Post");
    fill("Together with", "Hole 1");
    expect(optionsOf("Together with")).toEqual(["No more steps"]);
    expect(screen.getAllByRole("listitem").map(({ textContent }) => textContent)).toEqual(["Post", "Hole 1"]);
    press("Remove Post");
    await submit("Add");
    expect(kinds(fake)).toMatchObject([{ type: "linear_pattern", source: [IDS.plate, IDS.hole] }]);
  });

  it("T-PANEL-65 repeats a step once, also when it was picked as another one before", async () => {
    const fake = await open();
    start("mirror");
    fill("Together with", "Hole 1");
    fill("Mirror", "Hole 1");
    expect([chosen("Mirror"), screen.queryAllByRole("listitem")]).toEqual(["Hole 1", []]);
    await submit("Add");
    expect(kinds(fake)).toMatchObject([{ type: "mirror", source: IDS.hole }]);
  });

  it("T-PANEL-65 has no list beside the only step that can be repeated", async () => {
    await openWithout(IDS.hole);
    start("circular_pattern");
    expect([chosen("Repeat"), screen.queryByLabelText("Together with")]).toEqual(["Plate", null]);
  });

  it("T-PANEL-65 makes a grid with a second direction, which begins like the first", async () => {
    const fake = await openWithNumbers();
    start("linear_pattern");
    fill("Along", "Y axis");
    fill("Spacing", "15");
    tick(GRID);
    const row = ["Repeat", "Together with", "Along", "Spacing", "Count", `[${GRID}]`];
    expect(asked()).toEqual([...row, "Second direction", "Second spacing", "Second count", "Insert"]);
    expect([chosen("Second direction"), input("Second spacing").value, input("Second count").value]).toEqual([
      "X axis",
      "15",
      "2",
    ]);
    fill("Second direction", "An edge");
    fill("Second spacing", "= 4 * wall");
    fill("Second count", "= wall / gap");
    await submit("Add");
    expect(alerts()).toEqual(["Choose an axis."]);
    await pickPart("edge", 2);
    await submit("Add");
    const second = { axis: { type: "edge", edge: edge("upright/0") }, spacing: 8, count: 4 };
    expect(sent(fake)).toMatchObject([
      { kind: { spacing: 15, count: 3, second }, formulas: { "second.spacing": "4 * wall", "second.count": "wall / gap" } },
    ]);
  });

  it("T-PANEL-65 takes the second direction away again, with its formulas", async () => {
    const fake = await openWithNumbers();
    start("linear_pattern");
    tick(GRID);
    fill("Second count", "= wall");
    tick(GRID);
    expect(asked()).not.toContain("Second count");
    await submit("Add");
    const row = { type: "linear_pattern", source: POST, axis: { type: "x" }, spacing: 20, count: 3 };
    expect(sent(fake)).toEqual([{ id: "#1", name: "", kind: row }]);
  });
});

describe("T-PANEL-65 bodies that are moved", () => {
  it("T-PANEL-65 begins with the only body there is", async () => {
    await openWithout();
    start("move_bodies");
    expect(screen.getByRole("heading", { name: "Move bodies" })).toBeDefined();
    expect(input("Plate").checked).toBe(true);
    start("split_body");
    expect(screen.getByRole("heading", { name: "Split body" })).toBeDefined();
    expect(chosen("Body")).toBe("Plate");
  });

  it.each<[string, string[], () => unknown, FeatureKind & { type: "move_bodies" }]>([
    [
      "Move",
      ["Along X", "Along Y", "Along Z"],
      () => fill("Along Y", "= -wall"),
      { type: "move_bodies", bodies: [plate, post], motion: { type: "move", x: 0, y: -2, z: 0 } },
    ],
    [
      "Turn",
      ["Around", "Angle"],
      () => {
        fill("Around", "X axis");
        fill("Angle", "-45");
      },
      { type: "move_bodies", bodies: [plate, post], motion: { type: "turn", axis: { type: "x" }, angle: -45 } },
    ],
    [
      "Mirror",
      ["Across", "Offset"],
      async () => {
        fill("Across", "Flat face");
        await pickPart("face", TOP);
        fill("Offset", "= gap");
      },
      {
        type: "move_bodies",
        bodies: [plate, post],
        motion: { type: "mirror", plane: { type: "face", face: face("top"), offset: 0.5 } },
      },
    ],
    [
      "Scale",
      ["Factor"],
      () => fill("Factor", "1.02"),
      { type: "move_bodies", bodies: [plate, post], motion: { type: "scale", factor: 1.02 } },
    ],
  ])("T-PANEL-65 asks for what it takes to %s", async (motion, fields, enter, kind) => {
    const fake = await openWithNumbers();
    start("move_bodies");
    tick("Plate");
    tick("Post");
    fill("Motion", motion);
    expect(asked()).toEqual(["Bodies", "[Plate]", "[Post]", "Motion", ...fields, `[${COPIES}]`, "Insert"]);
    await enter();
    await submit("Add");
    expect(kinds(fake)).toEqual([kind]);
  });

  it("T-PANEL-65 leaves the body where it is and makes copies, each further on", async () => {
    const fake = await openWithNumbers();
    start("move_bodies");
    tick("Plate");
    fill("Along X", "90");
    tick(COPIES);
    expect(input("Copies").value).toBe("1");
    fill("Copies", "0");
    await submit("Add");
    expect([alerts(), input("Copies").value]).toEqual([["Make at least one copy."], "0"]);
    fill("Copies", "= 6 * gap");
    await submit("Add");
    expect(sent(fake)).toMatchObject([{ kind: { copies: 3 }, formulas: { copies: "6 * gap" } }]);
  });

  it("T-PANEL-65 makes one copy at most that is mirrored or scaled", async () => {
    const fake = await openWithNumbers();
    start("move_bodies");
    tick("Plate");
    tick(COPIES);
    fill("Copies", "= 2 * wall");
    fill("Motion", "Scale");
    fill("Factor", "2");
    expect(asked()).not.toContain("Copies");
    await submit("Add");
    expect(sent(fake)).toEqual([
      {
        id: "#1",
        name: "",
        kind: { type: "move_bodies", bodies: [plate], motion: { type: "scale", factor: 2 }, copies: 1 },
      },
    ]);
  });

  it.each(["-1", "2 %", "1/2"])("T-PANEL-65 does not take %s for a factor", async (text) => {
    const fake = await open();
    start("move_bodies");
    tick("Plate");
    fill("Motion", "Scale");
    fill("Factor", text);
    await submit("Add");
    expect([alerts(), kinds(fake)]).toEqual([["Enter a number."], []]);
  });
});

describe("T-PANEL-65 a body that is split", () => {
  it("T-PANEL-65 splits along any plane and keeps what is asked for", async () => {
    const fake = await openWithNumbers();
    start("split_body");
    expect([asked(), chosen("Keep")]).toEqual([["Body", "Along", "Offset", "Keep", "Insert"], "Both halves"]);
    fill("Body", "Post");
    fill("Along", "At an angle");
    fill("Around", "X axis");
    fill("Angle", "30");
    fill("Offset", "= 10 * wall");
    fill("Keep", "The half along the normal");
    await submit("Add");
    const plane = { type: "turned", from: { type: "xy" }, around: { type: "x" }, angle: 30, offset: 20 };
    expect(sent(fake)).toMatchObject([
      { kind: { type: "split_body", body: post, plane, keep: "front" }, formulas: { "plane.offset": "10 * wall" } },
    ]);
  });
});

describe("T-PANEL-65 steps that are opened again", () => {
  const upright = { type: "yz", offset: 3 } as const;
  const KINDS: [string, FeatureKind][] = [
    ["several steps", { type: "mirror", source: [IDS.hole, POST], plane: upright }],
    [
      "two directions",
      {
        type: "linear_pattern",
        source: POST,
        axis: { type: "x" },
        spacing: 5,
        count: 3,
        second: { axis: { type: "z" }, spacing: 6, count: 2 },
      },
    ],
    ["a mirrored copy", { type: "move_bodies", bodies: [post], motion: { type: "mirror", plane: upright }, copies: 1 }],
    ["turned copies", { type: "move_bodies", bodies: [plate, post], motion: { type: "turn", axis: { type: "z" }, angle: 60 }, copies: 5 }],
    [
      "one half",
      { type: "split_body", body: plate, plane: { type: "middle", first: face("bottom"), second: face("top"), offset: 1 }, keep: "back" },
    ],
  ];

  it.each(KINDS)("T-PANEL-65 sends back whole what has %s", async (_, kind) => {
    const fake = await openStep(kind);
    await submit("Apply");
    expect(kinds(fake)).toEqual([kind]);
  });

  it("T-PANEL-65 moves the body itself when the copies are taken away", async () => {
    const fake = await openStep({ type: "move_bodies", bodies: [post], motion: { type: "move", x: 1, y: 2, z: 3 }, copies: 4 });
    tick(COPIES);
    await submit("Apply");
    edit(STEP);
    expect(input(COPIES).checked).toBe(false);
    expect(kinds(fake)).toEqual([{ type: "move_bodies", bodies: [post], motion: { type: "move", x: 1, y: 2, z: 3 } }]);
  });
});

describe("T-PANEL-65 refused values", () => {
  const moved = (motion: string) => () => {
    tick("Plate");
    fill("Motion", motion);
    tick(COPIES);
  };

  it.each<[FormType, string, () => unknown, string]>([
    ["linear_pattern", "source", () => undefined, "Repeat"],
    ["linear_pattern", "source[0]", () => fill("Together with", "Hole 1"), "Repeat"],
    ["linear_pattern", "source[1]", () => fill("Together with", "Hole 1"), "Together with"],
    ["linear_pattern", "second.count", () => tick(GRID), "Second count"],
    ["linear_pattern", "second.axis", () => tick(GRID), "Second direction"],
    ["move_bodies", "bodies[0]", moved("Move"), "Bodies"],
    ["move_bodies", "motion.z", moved("Move"), "Along Z"],
    ["move_bodies", "motion.angle", moved("Turn"), "Angle"],
    ["move_bodies", "motion.factor", moved("Scale"), "Factor"],
    ["move_bodies", "motion.plane.offset", moved("Mirror"), "Across"],
    ["move_bodies", "copies", moved("Turn"), "Copies"],
    ["split_body", "plane.offset", () => fill("Body", "Plate"), "Offset"],
  ])("T-PANEL-65 shows in the form of a %s what is wrong with %s beside its field", async (type, field, enter, label) => {
    const fake = await open();
    start(type);
    enter();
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
});

describe("T-PANEL-65 the toolbar", () => {
  function Toolbar() {
    const part = useSession((state) => state.snapshot?.project.parts[0]);
    const state = useSession((state) => state.snapshot?.parts[IDS.bracket]);
    return part ? <FeatureToolbar part={part} state={state} /> : null;
  }

  it("T-PANEL-65 offers to move and to split as soon as there is a body", async () => {
    const fake = await openSample((project) => project.parts[0]?.features.splice(1));
    render(<Toolbar />);
    const isOffered = () =>
      ["Move", "Split"].map((name) => !screen.getByRole<HTMLButtonElement>("button", { name }).disabled);
    expect(isOffered()).toEqual([false, false]);
    const kind: FeatureKind = {
      type: "extrude",
      sketch: IDS.outline,
      distance: 5,
      direction: "normal",
      operation: { type: "new_body" },
    };
    const feature = { id: id(18), name: "", kind };
    await act(async () => fake.change("user", [{ type: "add_feature", part: IDS.bracket, feature, after: null }]));
    await settle();
    expect(isOffered()).toEqual([true, true]);
  });
});
