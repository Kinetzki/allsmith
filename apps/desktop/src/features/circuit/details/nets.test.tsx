import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { enter, noteAt, reasons } from "../../../../test/support/details";
import { draftAs, sentEdits, sentLabels, sentSteps, shownCircuit } from "../../../../test/support/drawing";
import { CIRCUIT, ITEMS, pin, symbol } from "../../../../test/support/electronics";
import { click, facts, fields, open } from "../../../../test/support/flat";
import { fill, submit, tick } from "../../../../test/support/form";
import { settle } from "../../../../test/support/open";
import type { CircuitEdit, Page, Project } from "../../../shared/contract";
import { undo } from "../../../shared/state/session";

const PIN_1 = `pin:${ITEMS.r1}:1`;
const PIN_2 = `pin:${ITEMS.r1}:2`;
const FREE_PIN = `pin:${ITEMS.r2}:1`;
const LABEL = `label:${ITEMS.label}`;
const SUPPLY = `supply:${ITEMS.supply}`;
const WIRE = `wire:${ITEMS.wire}`;

async function openItem(item: string, prepare?: (project: Project) => void) {
  const opened = await open(CIRCUIT, prepare);
  await click(opened.renderer, item);
  await settle();
  return opened;
}

const mainPage = (): Page => {
  const [page] = shownCircuit().pages;
  if (!page) throw new Error("The circuit has no page.");
  return page;
};
const pinsOf = (id: string) => shownCircuit().components.find((one) => one.id === id)?.pins;
const net = () => facts().find(([name]) => name === "Net")?.[1];
const drawn = (marks: object): CircuitEdit => ({
  type: "draw",
  page: ITEMS.mainPage,
  wires: [],
  labels: [],
  supplies: [],
  texts: [],
  ...marks,
});
const label = (net: string) => ({ id: ITEMS.label, net, at: [50, 80], turn: 0 });
const question = () => screen.queryByRole("dialog", { name: "Two nets become one" })?.querySelector("p")?.textContent;

describe("T-CIRCUITUI-01: the details of a pin", () => {
  it("give it a net, change that, and take it away", async () => {
    const { fake } = await openItem(FREE_PIN);
    expect([fields()[0], net()]).toEqual([["Net name", ""], "None"]);
    await enter("Net name", " LAMP ");
    expect(net()).toBe("LAMP");
    await enter("Net name", "LAMP_2");
    await enter("Net name", "");
    expect(net()).toBe("None");
    const pins = [`${ITEMS.r2}.1`];
    expect(sentSteps(fake)).toEqual([
      [{ type: "connect", net: "LAMP", pins }],
      [{ type: "connect", net: "LAMP_2", pins }],
    ]);
    expect(sentEdits(fake)).toEqual([[{ type: "set_pins", component: ITEMS.r2, pins: { "1": null } }]]);
    expect([...sentLabels(fake), fake.applied[0]?.label]).toEqual(["Connect pin", "Connect pin", "Take name from pin"]);
    await act(undo);
    expect(fields()[0]).toEqual(["Net name", "LAMP_2"]);
  });

  it("mark it as left open, and take the mark away", async () => {
    const { fake } = await openItem(PIN_2);
    tick("Left open on purpose");
    await settle();
    await settle();
    expect(pinsOf(ITEMS.r1)?.["2"]).toBeUndefined();
    tick("Left open on purpose");
    await settle();
    await settle();
    expect(sentEdits(fake)).toEqual([[{ type: "set_pins", component: ITEMS.r1, pins: { "2": null } }]]);
    expect(sentSteps(fake)).toEqual([[{ type: "leave_open", pins: [`${ITEMS.r1}.2`] }]]);
    expect(fields()[1]).toEqual(["Left open on purpose", true]);
  });

  it("offer the names of the circuit, and say why one was refused", async () => {
    const { fake } = await openItem(FREE_PIN);
    const { list } = screen.getByLabelText<HTMLInputElement>("Net name");
    expect([...(list?.options ?? [])].map(({ value }) => value)).toEqual(["GND", "LED"]);
    expect(noteAt("Net name")).toBe("At this pin only.");
    fake.refuse("change_draft", { code: "INVALID_ARGS", message: "steps[0].pins: R2.1 must stay unconnected", details: { field: "steps[0].pins" } });
    await enter("Net name", "LED");
    expect(noteAt("Net name")).toBe("R2.1 must stay unconnected.");
    expect(pinsOf(ITEMS.r2)).toEqual({});
  });
});

describe("T-CIRCUITUI-01: the details of a net name and of a supply symbol", () => {
  it("change the name at this place only", async () => {
    const { fake } = await openItem(LABEL);
    expect(noteAt("Name")).toBe("At this place only.");
    await enter("Name", "LAMP");
    expect(sentEdits(fake)).toEqual([[drawn({ labels: [label("LAMP")] })]]);
    expect(fake.applied[0]?.label).toBe("Change net name");
    expect(mainPage().labels).toEqual([label("LAMP")]);
    expect(pinsOf(ITEMS.r1)?.["1"]).toMatchObject({ net: "LED" });
    await act(undo);
    expect(fields()).toEqual([["Name", "LED"]]);
  });

  it("change the name of a supply symbol", async () => {
    const { fake } = await openItem(SUPPLY);
    await enter("Name", "AGND");
    const supply = { id: ITEMS.supply, symbol: ITEMS.groundSymbol, net: "AGND", at: [100, 90], turn: 0, mirrored: false };
    expect(sentEdits(fake)).toEqual([[drawn({ supplies: [supply] })]]);
    expect(fields()).toEqual([["Name", "AGND"]]);
  });

  it.each([LABEL, SUPPLY])("say at the field that %s needs a name", async (item) => {
    await openItem(item);
    const [before] = fields();
    await enter("Name", "");
    expect(noteAt("Name")).toBe("Must not be empty.");
    await act(async () => void fireEvent.keyDown(screen.getByLabelText("Name"), { key: "Escape" }));
    expect(fields()[0]).toEqual(before);
  });

  it("have no name for a mark that names no net", async () => {
    const flag = symbol(ITEMS.groundSymbol, "PWR_FLAG", [{ ...pin("1", "", 0), kind: "power_output" }], { kind: "supply" });
    await openItem(SUPPLY, ({ symbols }) => (symbols[1] = flag));
    expect(fields()).toEqual([]);
    expect(facts()).toEqual([["Symbol", "PWR_FLAG"], ["Page", "Main"]]);
    expect(screen.queryByRole("button", { name: "Rename the net…" })).toBeNull();
  });
});

describe("T-CIRCUITUI-01: renaming a whole net", () => {
  const dialog = () => screen.queryByRole("dialog", { name: "Rename the net" });
  const ask = () => submit("Rename the net…");
  const rename = async (name: string) => {
    fill("New name", name);
    await submit("Rename");
    await settle();
  };

  it.each([
    ["a net name", LABEL, "LED"],
    ["a supply symbol", SUPPLY, "GND"],
    ["a wire", WIRE, "LED"],
    ["a pin", PIN_1, "LED"],
  ])("is offered for %s, and is one change", async (_, item, from) => {
    const { fake } = await openItem(item);
    await ask();
    const field = screen.getByLabelText<HTMLInputElement>("New name");
    expect([field.value, field.selectionStart, field.selectionEnd]).toEqual([from, 0, from.length]);
    await rename(" MAIN ");
    expect(dialog()).toBeNull();
    expect(sentSteps(fake)).toEqual([[{ type: "rename_net", from, to: "MAIN", joins: false }]]);
    expect(sentLabels(fake)).toEqual(["Rename net"]);
    const names = [...mainPage().labels, ...mainPage().supplies].map((one) => one.net);
    expect(names).toEqual(from === "LED" ? ["MAIN", "GND"] : ["LED", "MAIN"]);
    expect(pinsOf(ITEMS.r1)?.["1"]).toMatchObject({ net: from === "LED" ? "MAIN" : "LED" });
  });

  it("is not offered for a wire of a net without a name", async () => {
    await openItem(WIRE, ({ circuits }) => Object.assign(circuits[0]?.pages[0] ?? {}, { labels: [] }));
    expect(net()).toBe("None");
    expect(screen.queryByRole("button", { name: "Rename the net…" })).toBeNull();
  });

  it("asks for a name, does nothing without another one, and nothing after Cancel", async () => {
    const { fake } = await openItem(LABEL);
    await ask();
    await rename("  ");
    expect(noteAt("New name")).toBe("Enter a name.");
    fill("New name", "LAMP");
    expect(noteAt("New name")).toBe("It changes wherever the net is named in this circuit.");
    await submit("Cancel");
    expect(dialog()).toBeNull();
    await ask();
    await rename("LED");
    expect(dialog()).toBeNull();
    expect(sentSteps(fake)).toEqual([]);
  });

  it("stays open with the reason when it is refused", async () => {
    const { fake } = await openItem(LABEL);
    fake.refuse("change_draft", { code: "INVALID_ARGS", message: "steps[0].to: that name is too long", details: { field: "steps[0].to" } });
    await ask();
    await rename("LAMP");
    expect(noteAt("New name")).toBe("That name is too long.");
    fake.off("change_draft");
    await rename("LAMP");
    expect(dialog()).toBeNull();
    expect(mainPage().labels.map(({ net }) => net)).toEqual(["LAMP"]);
  });

  it("T-CIRCUITUI-02: asks which name stays when there is a net of that name already", async () => {
    const { fake } = await openItem(LABEL);
    await ask();
    await rename("GND");
    expect(question()).toBe("This connects LED with GND. Which name does the net keep?");
    await submit("GND");
    await settle();
    expect(sentSteps(fake)[1]).toEqual([{ type: "rename_net", from: "LED", to: "GND", joins: true }]);
    expect(sentSteps(fake)).toHaveLength(2);
    expect([question(), dialog()]).toEqual([undefined, null]);
    expect(fields()).toEqual([["Name", "GND"]]);
  });
});

describe("T-CIRCUITUI-02: a name in the details that would join two nets", () => {
  /** On the wire of the sample there is a name already, and here comes another one. */
  const withSecond = ({ circuits }: Project) => {
    circuits[0]?.pages[0]?.labels.push({ id: "second", net: "LED", at: [62.7, 80], turn: 0 });
  };
  const second = (net: string) => drawn({ labels: [{ id: "second", net, at: [62.7, 80], turn: 0 }] });
  const names = () => mainPage().labels.map((one) => one.net);

  it.each([
    ["SDA", [{ type: "rename_net", from: "LED", to: "SDA", joins: true }, second("SDA")], ["SDA", "SDA"]],
    // The other name only came with the change, so that nothing has to be renamed.
    ["LED", [second("LED")], ["LED", "LED"]],
  ])("asks which one stays: %s", async (kept, edits, after) => {
    const { fake } = await openItem("label:second", withSecond);
    await enter("Name", "SDA");
    expect(question()).toBe("This connects LED with SDA. Which name does the net keep?");
    expect(names()).toEqual(["LED", "LED"]);
    await submit(kept);
    await settle();
    expect(sentEdits(fake)).toEqual([[second("SDA")], edits]);
    expect(names()).toEqual(after);
    expect([question(), reasons(), fields()]).toEqual([undefined, [], [["Name", kept]]]);
  });

  it("changes nothing after Cancel, and the field shows the old name again", async () => {
    const { fake } = await openItem("label:second", withSecond);
    await enter("Name", "SDA");
    await submit("Cancel");
    await settle();
    expect(sentEdits(fake)).toHaveLength(1);
    expect([names(), fields()]).toEqual([["LED", "LED"], [["Name", "LED"]]]);
    expect(reasons()).toEqual([]);
  });
});

describe("the net of a wire", () => {
  it("follows a change by an agent", async () => {
    const { fake } = await openItem(WIRE);
    expect(net()).toBe("LED");
    await draftAs(fake, "agent", [{ type: "rename_net", from: "LED", to: "LAMP", joins: false }]);
    expect(net()).toBe("LAMP");
  });

  it("says why it cannot be read, and shows names as they are", async () => {
    const { fake, renderer, view } = await open(CIRCUIT);
    fake.on("query_nets", () => ["<b>LED</b>"]);
    await click(renderer, WIRE);
    await settle();
    expect(net()).toBe("<b>LED</b>");
    expect(view.container.querySelector("b")).toBeNull();
    fake.refuse("query_nets", { code: "INTERNAL", message: "The app is confused." });
    await draftAs(fake, "agent", [{ type: "add_page" }]);
    expect(reasons()).toEqual(["The net could not be read. The app is confused."]);
  });
});

describe("T-CIRCUITUI-01: the details of a text", () => {
  const TEXT = `text:${ITEMS.note}`;
  const style = { size: [1.27, 1.27], pen: 0.15, italic: false, horizontal: "center", vertical: "center" };
  const note = (text: string, changed: object = {}) =>
    drawn({ texts: [{ id: ITEMS.note, text, place: { at: [20, 20], angle: 0, style: { ...style, ...changed }, hidden: false } }] });

  it("change its words, also over several lines, and its size with the pen", async () => {
    const { fake } = await openItem(TEXT);
    await enter("Text", "Blinks\ntwice");
    await enter("Size", "2.54");
    expect(sentEdits(fake)).toEqual([
      [note("Blinks\ntwice")],
      [note("Blinks\ntwice", { size: [2.54, 2.54], pen: 0.3 })],
    ]);
    expect(fake.applied.map(({ label }) => label)).toEqual(["Change text", "Change text size"]);
    expect(fields()).toEqual([["Text", "Blinks\ntwice"], ["Size", "2.54"]]);
  });

  it("cannot be empty, because nobody would find it again", async () => {
    const { fake } = await openItem(TEXT);
    await enter("Text", "  ");
    expect(noteAt("Text")).toBe("Enter a text, or delete it.");
    expect(sentEdits(fake)).toEqual([]);
  });

  it("say at the field why a size was refused", async () => {
    const { fake } = await openItem(TEXT);
    fake.refuse("change_apply", {
      code: "INVALID_ARGS",
      message: "edits[0].texts[0].place.style.size: must be larger than 0",
      details: { field: "edits[0].texts[0].place.style.size" },
    });
    await enter("Size", "0");
    expect(noteAt("Size")).toBe("Must be larger than 0.");
    expect(within(screen.getByRole("region", { name: "Selection" })).getAllByRole("alert")).toHaveLength(1);
  });
});
