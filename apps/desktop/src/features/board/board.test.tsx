import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { piecesBeside, piecesOf } from "../../../test/support/boardPage";
import { BOARD, board, captionsOf, component, ITEMS, loose, placement } from "../../../test/support/electronics";
import { click, facts, fields, listed, marked, open, picture } from "../../../test/support/flat";
import { press, submit } from "../../../test/support/form";
import { changeAs } from "../../../test/support/open";
import type { Area, Command, Project, Shape } from "../../shared/contract";
import { itemSelection } from "../../shared/state/itemSelection";

const area: Area = {
  id: ITEMS.area,
  name: "Ground",
  layers: ["*.Cu"],
  outline: [[0, 0], [10, 0], [10, 10]],
  cutouts: [],
  kind: {
    type: "copper",
    net: "GND",
    priority: 0,
    fill: { clearance: 0.5, min_width: 0.25, pads: "spokes", spoke_gap: 0.5, spoke_width: 0.5, islands: "remove" },
  },
};

const EDGE: Shape = { type: "rectangle", from: [0, 0], to: [50, 30] };

const keepout: Area = {
  ...area,
  id: ITEMS.keepout,
  name: "",
  layers: ["F.Cu"],
  kind: { type: "keepout", forbids: { tracks: true, vias: true, pads: false, areas: true, components: false } },
};

const titles = () =>
  within(screen.getByRole("region", { name: /^Selection/ }))
    .getAllByRole("heading", { level: 3 })
    .map(({ textContent }) => textContent);

const withR1 = (content: Partial<ReturnType<typeof component>>) => ({ circuits }: Project) => {
  Object.assign(circuits[0]?.components[2] ?? {}, content);
};

describe("the details of what is selected on a board", () => {
  const PLACE = [["Side", "Back"], ["Position", "12.7, 25.4\u00a0mm"], ["Angle", "90°"]];

  it.each<[string, string, string[][]]>([
    [
      `component:${ITEMS.r1}`,
      "Component",
      [
        ["Reference", "R1"],
        ["Value", "10k"],
        ["Symbol", "Resistor"],
        ["Footprint", "R_0603"],
        ...PLACE,
        ["Status", "Locked"],
      ],
    ],
    [
      `component:${ITEMS.r2}`,
      "Component",
      [
        ["Reference", "R2"],
        ["Value", "330"],
        ["Symbol", "Resistor"],
        ["Footprint", "None chosen"],
        ["Status", "Not fitted, no place yet"],
      ],
    ],
    [
      `loose:${ITEMS.hole}`,
      "Footprint",
      [
        ["Reference", "H1"],
        ["Value", "M3"],
        ["Footprint", "MountingHole"],
        ["Side", "Front"],
        ["Position", "3, 4\u00a0mm"],
        ["Angle", "0°"],
      ],
    ],
    [`pad:component:${ITEMS.r1}:1`, "Pad", [["Number", "2"], ["Component", "R1"]]],
    [`pad:loose:${ITEMS.hole}:0`, "Pad", [["Number", "None"], ["Net", "None"], ["Footprint", "H1"]]],
    [
      `track:${ITEMS.track}`,
      "Track",
      [["Net", "LED"], ["Layer", "Front copper"], ["Width", "0.25\u00a0mm"], ["Length", "5\u00a0mm"]],
    ],
    [
      `via:${ITEMS.via}`,
      "Via",
      [["Net", "None"], ["Diameter", "0.8\u00a0mm"], ["Hole", "0.4\u00a0mm"], ["Layers", "Front copper to Back copper"]],
    ],
    [`area:${ITEMS.area}`, "Copper area", [["Name", "Ground"], ["Net", "GND"], ["Layers", "Front copper, Back copper"]]],
    [`area:${ITEMS.keepout}`, "Keep-out area", [["Name", "None"], ["Layers", "Front copper"]]],
    [`text:${ITEMS.title}`, "Text", [["Text", "Blinker 1.0"], ["Layer", "Front print"]]],
    [`drawing:${ITEMS.arrow}`, "Drawing", [["Shape", "Circle"], ["Layer", "Drawings"]]],
  ])("tells about %s among several things", async (item, kind, expected) => {
    const { renderer } = await open(BOARD, ({ boards }) => boards[0]?.areas.push(area, keepout));
    await click(renderer, item);
    await click(renderer, `component:${ITEMS.r10}`, { shiftKey: true });
    expect(titles()).toEqual([kind, "Component"]);
    const ofR10 = [
      ["Reference", "R10"],
      ["Value", "1k"],
      ["Symbol", "Resistor"],
      ["Footprint", "R_0603"],
      ["Status", "No place yet"],
    ];
    expect(facts()).toEqual([...expected, ...ofR10]);
  });

  const IS_R1 = [["Reference", "R1"], ["Value", "10k"], ["Symbol", "Resistor"], ["Footprint", "R_0603"]];
  const SHOWN: [string, boolean][] = [["Show reference", true], ["Show value", true]];

  it.each<[string, string, string[][], [string, string | boolean][]]>([
    [
      `component:${ITEMS.r1}`,
      "Component",
      IS_R1,
      [["X", "12.7"], ["Y", "25.4"], ["Angle", "90"], ["Side", "Back"], ["Locked", true], ...SHOWN],
    ],
    [
      `component:${ITEMS.r2}`,
      "Component",
      [
        ["Reference", "R2"],
        ["Value", "330"],
        ["Symbol", "Resistor"],
        ["Footprint", "None chosen"],
        ["Status", "Not fitted, no place yet"],
      ],
      [],
    ],
    [
      `loose:${ITEMS.hole}`,
      "Footprint",
      [["Footprint", "MountingHole"]],
      [
        ["Reference", "H1"],
        ["Value", "M3"],
        ["X", "3"],
        ["Y", "4"],
        ["Angle", "0"],
        ["Side", "Front"],
        ["Locked", false],
        ...SHOWN,
      ],
    ],
    [`pad:component:${ITEMS.r1}:1`, "Pad", [["Number", "2"], ["Component", "R1"], ["Net", "None"]], []],
    [`pad:loose:${ITEMS.hole}:0`, "Pad", [["Number", "None"], ["Net", "None"], ["Footprint", "H1"]], []],
    [
      `track:${ITEMS.track}`,
      "Track",
      [["Layer", "Front copper"], ["Length", "5\u00a0mm"]],
      [["Width", "0.25"], ["Net", "LED"]],
    ],
    [
      `via:${ITEMS.via}`,
      "Via",
      [["Layers", "Front copper to Back copper"]],
      [["Diameter", "0.8"], ["Hole", "0.4"], ["Rings", "On every layer"], ["Net", ""]],
    ],
    [
      `area:${ITEMS.area}`,
      "Copper area",
      [],
      [
        ["Name", "Ground"],
        ["Net", "GND"],
        ["Priority", "0"],
        ["Distance", "0.5"],
        ["Smallest width", "0.25"],
        ["Joins pads", "With spokes"],
        ["Gap around pads", "0.5"],
        ["Width of spokes", "0.5"],
        ["Loose pieces", "Left out"],
        ["Front copper", true],
        ["Back copper", true],
      ],
    ],
    [
      `area:${ITEMS.keepout}`,
      "Keep-out area",
      [],
      [
        ["Name", ""],
        ["Front copper", true],
        ["Back copper", false],
        ["Tracks", true],
        ["Vias", true],
        ["Pads", false],
        ["Copper areas", true],
        ["Components", false],
      ],
    ],
    [
      `text:${ITEMS.title}`,
      "Text",
      [],
      [
        ["Text", "Blinker 1.0"],
        ["Layer", "Front print \u00b7 F.SilkS"],
        ["Size", "1.27"],
        ["Pen", "0.15"],
        ["Angle", "0"],
        ["Across", "Centre"],
        ["Upright", "Middle"],
      ],
    ],
    [
      `drawing:${ITEMS.arrow}`,
      "Drawing",
      [["Shape", "Circle"]],
      [["Layer", "Drawings \u00b7 Dwgs.User"], ["Width", "0.12"], ["Filled", false]],
    ],
  ])("tells about %s alone, with a field for all that can be changed", async (item, kind, expected, inFields) => {
    const { renderer } = await open(BOARD, ({ boards }) => boards[0]?.areas.push(area, keepout));
    await click(renderer, item);
    expect(titles()).toEqual([kind]);
    expect(facts()).toEqual(expected);
    expect(fields()).toEqual(inFields);
  });

  it("measures in the units of the project", async () => {
    const { renderer } = await open(BOARD, (project) => (project.units = "inches"));
    await click(renderer, `component:${ITEMS.r1}`);
    expect(fields().slice(0, 2)).toEqual([["X", "0.5"], ["Y", "1"]]);
    await click(renderer, `component:${ITEMS.r2}`, { shiftKey: true });
    expect(facts()).toContainEqual(["Position", "0.5, 1\u00a0in"]);
  });

  it("tells the net of a pad that belongs to no component, and calls it by its footprint without a reference", async () => {
    const { renderer } = await open(BOARD, ({ boards }) => {
      const clip = loose(ITEMS.hole, "", { footprint: ITEMS.resistorFootprint, pads: { "2": "GND" } });
      Object.assign(boards[0] ?? {}, { loose: [clip] });
    });
    await click(renderer, `pad:loose:${ITEMS.hole}:1`);
    expect(facts()).toEqual([["Number", "2"], ["Net", "GND"], ["Footprint", "R_0603"]]);
  });

  it("follows a component that gets a place", async () => {
    const { fake, renderer } = await open(BOARD);
    await click(renderer, `component:${ITEMS.r10}`);
    expect(facts()).toContainEqual(["Status", "No place yet"]);
    const place: Command = {
      type: "edit_board",
      board: ITEMS.board,
      edits: [{ type: "place", placement: placement(ITEMS.r10, 5, 6) }],
    };
    await changeAs(fake, "agent", [place]);
    expect(facts()).toHaveLength(4);
    expect(fields()).toEqual([["X", "5"], ["Y", "6"], ["Angle", "0"], ["Side", "Front"], ["Locked", false], ...SHOWN]);
  });

  it.each([
    ["a component that is not meant for the board", `component:${ITEMS.r1}`],
    ["a pad of one", `pad:component:${ITEMS.r1}:0`],
    ["a pad that its footprint does not have", `pad:loose:${ITEMS.hole}:7`],
    ["something that is gone", `track:${ITEMS.missing}`],
    ["something of an unknown kind", `rocket:${ITEMS.track}`],
  ])("ignores %s", async (_, item) => {
    const { renderer } = await open(
      BOARD,
      withR1({ presence: { on_board: false, in_bill: true, in_placement: false } }),
    );
    await click(renderer, item);
    expect(itemSelection.get().selected).toEqual([]);
  });
});

describe("the components on a board", () => {
  it("are listed with the footprints that have none, and first come those without a place", async () => {
    await open(BOARD);
    expect(listed()).toEqual(["R2 330", "R10 1k", "H1 M3", "R1 10k"]);
  });

  it("are only those that are meant for it", async () => {
    await open(BOARD, withR1({ presence: { on_board: false, in_bill: true, in_placement: false } }));
    expect(listed()).toEqual(["R2 330", "R10 1k", "H1 M3"]);
  });

  it.each([
    ["R1 10k", piecesOf(`component:${ITEMS.r1}`), [12.7, 25.4, 5]],
    ["H1 M3", [`loose:${ITEMS.hole}`, `pad:loose:${ITEMS.hole}:0`, ...captionsOf(`loose:${ITEMS.hole}`)], [3, 4, 5]],
  ])("are selected with their pads and texts and brought into view at a click on %s", async (row, pieces, place) => {
    const { renderer } = await open(BOARD);
    await submit(row);
    expect(renderer.last("show")).toEqual([...place, false]);
    expect(renderer.last("setHighlight")?.[1]).toEqual(pieces);
  });

  it("T-PANEL-13 stay listed while something is selected, and the selected ones are marked", async () => {
    const { renderer } = await open(BOARD);
    expect(marked()).toEqual([]);
    await click(renderer, `component:${ITEMS.r1}`);
    await click(renderer, `loose:${ITEMS.hole}`, { ctrlKey: true });
    expect(listed()).toEqual(["R2 330", "R10 1k", "H1 M3", "R1 10k"]);
    expect(marked()).toEqual(["H1 M3", "R1 10k"]);
    await click(renderer, undefined);
    expect(marked()).toEqual([]);
    expect(screen.getByText(/^Select something in the picture/)).toBeDefined();
  });

  it("are found among everything when they have no place yet", async () => {
    const { renderer } = await open(BOARD);
    await submit("R10 1k");
    expect([renderer.count("fit"), renderer.count("show")]).toEqual([1, 0]);
    expect(renderer.last("setHighlight")?.[1]).toEqual(piecesBeside(`component:${ITEMS.r10}`));
    press("Clear the selection");
    await submit("R10 1k");
    expect(renderer.count("fit")).toBe(2);
  });

  it("can be told about even without a footprint in the project", async () => {
    const { renderer } = await open(BOARD, (project) => (project.footprints = []));
    await submit("R1 10k");
    expect(renderer.last("show")).toEqual([12.7, 25.4, 5, false]);
    expect(facts()).toContainEqual(["Footprint", "Missing in this project"]);
  });
});

describe("a board without an edge", () => {
  it("says so and offers to set it, whether it has a circuit or not", async () => {
    const { fake } = await open(BOARD, ({ boards }) => (boards[0] = board(ITEMS.board, "Empty")));
    expect(picture().textContent).toBe("This board has no edge yet. Set the edge…");
    expect(screen.getByText("There are no components yet.")).toBeDefined();
    await changeAs(fake, "agent", [
      { type: "edit_board", board: ITEMS.board, edits: [{ type: "set_outline", outline: { type: "own", shapes: [EDGE] } }] },
    ]);
    fireEvent.pointerLeave(picture());
    expect(picture().textContent).toBe("");
  });
});
