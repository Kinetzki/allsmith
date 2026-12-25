import { describe, expect, it } from "vitest";

import { board, component, electronics, footprint, ITEMS, loose, pad, placement } from "../../../../test/support/electronics";
import { id, sampleProject } from "../../../dev/sample";
import { type Board, layerColors, type Project } from "../../../shared/contract";
import { layerLabel } from "./names";
import { layersOf } from "./stack";

const ALWAYS = [
  "F.SilkS",
  "B.SilkS",
  "F.Mask",
  "B.Mask",
  "F.Paste",
  "B.Paste",
  "F.CrtYd",
  "B.CrtYd",
  "F.Fab",
  "B.Fab",
  "Edge.Cuts",
];

const project = (content: Partial<Project> = {}): Project => ({ ...sampleProject(), ...electronics(), ...content });

const others = (content: Partial<Board>, using: Partial<Project> = {}) =>
  layersOf(project(using), board(id(560), "Test", content)).filter((layer) => ![...ALWAYS, "F.Cu", "B.Cu"].includes(layer));

describe("the layers of a board", () => {
  it.each([
    [2, ["F.Cu", "B.Cu"]],
    [4, ["F.Cu", "In1.Cu", "In2.Cu", "B.Cu"]],
    [6, ["F.Cu", "In1.Cu", "In2.Cu", "In3.Cu", "In4.Cu", "B.Cu"]],
  ])("are, with %i of copper, those from the front to the back and then the others", (count, copper) => {
    expect(layersOf(project(), board(id(560), "Test", { copper_layers: count }))).toEqual([...copper, ...ALWAYS]);
  });

  it("go on with what else something lies on, in KiCad's order", () => {
    const text = { ...electronics().boards[0]!.texts[0]!.text, layer: "User.2" };
    const drawing = { ...electronics().boards[0]!.drawings[0]!.drawing, layer: "Dwgs.User" };
    const area = { id: ITEMS.area, name: "", outline: [], cutouts: [], layers: ["*.Cu", "Margin"] };
    const forbids = { tracks: true, vias: true, pads: true, areas: true, components: true };
    expect(
      others({
        texts: [{ id: ITEMS.title, text }],
        drawings: [{ id: ITEMS.arrow, drawing, net: null }],
        areas: [{ ...area, kind: { type: "keepout", forbids } }],
      }),
    ).toEqual(["Dwgs.User", "Margin", "User.2"]);
  });

  describe("with a footprint that has glue on its front", () => {
    const glued = footprint(ITEMS.resistorFootprint, "Glued", [pad("1", 0, ["F.Cu"])], ["F.Adhes"]);
    const using = { footprints: [glued] };
    const only = (content: Parameters<typeof component>[2] = {}) => ({
      ...using,
      circuits: [{ ...electronics().circuits[0]!, components: [component(ITEMS.r1, "R1", content)] }],
    });

    it.each<[string, Partial<Board>, Partial<Project>, string[]]>([
      ["on the front", { placements: [placement(ITEMS.r1, 0, 0)] }, only(), ["F.Adhes"]],
      ["on the back", { placements: [placement(ITEMS.r1, 0, 0, { side: "back" })] }, only(), ["B.Adhes"]],
      ["without a place", {}, only(), ["F.Adhes"]],
      ["not meant for the board", {}, only({ presence: { on_board: false, in_bill: true, in_placement: true } }), []],
    ])("contain the glue of a component %s", (_, content, needed, expected) => {
      expect(others({ circuit: ITEMS.circuit, ...content }, needed)).toEqual(expected);
    });

    it("contain the glue of a footprint without a component", () => {
      const turned = loose(ITEMS.hole, "", { footprint: ITEMS.resistorFootprint, side: "back" });
      expect(others({ loose: [turned] }, using)).toEqual(["B.Adhes"]);
    });
  });
});

describe("the names of layers", () => {
  it.each([
    ["F.Cu", "Front copper · F.Cu"],
    ["In1.Cu", "Inner copper 1 · In1.Cu"],
    ["In30.Cu", "Inner copper 30 · In30.Cu"],
    ["B.Cu", "Back copper · B.Cu"],
    ["F.SilkS", "Front print · F.SilkS"],
    ["B.Mask", "Back solder mask · B.Mask"],
    ["F.Paste", "Front solder paste · F.Paste"],
    ["B.CrtYd", "Back courtyard · B.CrtYd"],
    ["F.Fab", "Front body · F.Fab"],
    ["B.Adhes", "Back glue · B.Adhes"],
    ["Edge.Cuts", "Board edge · Edge.Cuts"],
    ["Margin", "Margin · Margin"],
    ["Dwgs.User", "Drawings · Dwgs.User"],
    ["Cmts.User", "Comments · Cmts.User"],
    ["Eco1.User", "Changes 1 · Eco1.User"],
    ["User.45", "User layer 45 · User.45"],
  ])("say in plain words what %s is", (layer, label) => {
    expect(layerLabel(layer)).toBe(label);
  });

  it("are plain for every layer that KiCad has", () => {
    const layers = Object.keys(layerColors).filter((name) => name !== "background" && name !== "Margin");
    expect(layers).toHaveLength(94);
    expect(layers.filter((layer) => layerLabel(layer) === `${layer} · ${layer}`)).toEqual([]);
  });
});
