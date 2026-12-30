import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { noteAt, reasons } from "../../../../test/support/details";
import { board, component, electronics, ITEMS, placement } from "../../../../test/support/electronics";
import { fill, holdBack, press, submit, tick, turnTo } from "../../../../test/support/form";
import { changeAs, openSample, settle } from "../../../../test/support/open";
import { choice, chosen, input, optionsOf } from "../../../../test/support/partForm";
import type { FakeBackend } from "../../../dev/fakeBackend";
import { id } from "../../../dev/sample";
import type { Project } from "../../../shared/contract";
import { openDocument, workspace } from "../../../shared/state/workspace";
import { ModeTabs } from "./ModeTabs";
import { ProjectBrowser } from "./ProjectBrowser";

const [PLUG, RESISTOR, OTHER_BOARD] = [id(580), id(581), id(582)];
const FORM = "Case for a board";
const [OUTLINE, SCREWS] = ["The walls follow the outline of the board", "Screws go through the holes of the board"];
const SIZES = [
  "Gap around the board",
  "Walls",
  "Room below the board",
  "Floor and lid",
  "Room above the board",
  "Radius of the corners",
  "Lip of the lid",
  "Play of the lid",
  "Gap in the openings",
];

/** The board has a plug at its left edge and a resistor at its right one, and a hole for an M3 screw. */
async function openProject(change: (project: Project) => void = () => undefined): Promise<FakeBackend> {
  const fake = await openSample((project) => {
    Object.assign(project, electronics());
    project.circuits[0]?.components.push(component(PLUG, "J1", { value: "USB-C" }), component(RESISTOR, "R3"));
    project.boards[0]?.placements.push(placement(PLUG, 1, 15), placement(RESISTOR, 49, 15));
    change(project);
  });
  render(
    <>
      <ModeTabs />
      <ProjectBrowser />
    </>,
  );
  await settle();
  return fake;
}

async function open(change?: (project: Project) => void): Promise<FakeBackend> {
  const fake = await openProject(change);
  await submit(FORM);
  return fake;
}

const withoutHole = ({ boards }: Project) => void boards.forEach((one) => (one.loose = []));
const withOtherBoard = ({ boards }: Project) =>
  void boards.push(board(OTHER_BOARD, "Lamp", { outline: { type: "own", shapes: [{ type: "circle", center: [0, 0], radius: 20 }] } }));

const asked = (fake: FakeBackend, command: string) => fake.calls.flatMap((call) => (call.command === command ? [call.args] : []));
const plansFor = (fake: FakeBackend) => asked(fake, "query_case").map(({ choices }) => choices);
const sizes = () => SIZES.map((label) => input(label).value);
const ticks = () =>
  [...document.querySelectorAll<HTMLInputElement>("dialog .ui-checkbox input")].map(
    (box) => [box.closest("label")?.textContent, box.checked] as const,
  );
const button = (name: string | RegExp) => screen.getByRole<HTMLButtonElement>("button", { name });
const canMake = () => !button("Make the case").disabled;
const body = () => screen.getByRole("dialog").textContent;

async function type(label: string, value: string): Promise<void> {
  fill(label, value);
  await settle();
}

async function tickAt(label: string): Promise<void> {
  tick(label);
  await settle();
}

describe("T-PANEL-75 a case for a board", () => {
  it("T-PANEL-75 begins as the app suggests it, and is shown with the board in it", async () => {
    const fake = await open();
    expect(chosen("Board")).toBe("Blinker board");
    expect(sizes()).toEqual(["1", "2", "5", "2", "3.1", "3", "3", "0.3", "1"]);
    expect(ticks()).toEqual([[OUTLINE, true], [SCREWS, true], ["J1 (USB-C)", true], ["R3 (10k)", false]]);
    await submit("Make the case");
    await settle();
    expect(asked(fake, "tool_make_case")).toEqual([{ board: ITEMS.board, choices: {} }]);
    expect(screen.queryByRole("dialog")).toBeNull();
    const made = fake.project.assemblies.at(-1);
    expect([made?.name, workspace.get().document]).toEqual(["Blinker board in its case", { type: "assembly", id: made?.id }]);
  });

  it("T-PANEL-75 gets what the user has changed, and the rest goes on following the board", async () => {
    const fake = await open();
    await type("Gap around the board", "2.5");
    await type("Walls", "0.1in");
    await tickAt(SCREWS);
    const choices = { gap: 2.5, wall: 2.54, screws: false };
    expect(plansFor(fake).at(-1)).toEqual(choices);
    expect(sizes().slice(0, 3)).toEqual(["2.5", "0.1in", "5"]);
    await submit("Make the case");
    expect(asked(fake, "tool_make_case")).toEqual([{ board: ITEMS.board, choices }]);
  });

  it("T-PANEL-75 has openings for what is ticked", async () => {
    const fake = await open();
    const letAnswer = holdBack(fake, "query_case", () => undefined);
    fill("Walls", "3");
    // What the app has not answered yet is not forgotten.
    tick("R3 (10k)");
    tick("J1 (USB-C)");
    expect(ticks().slice(2)).toEqual([["J1 (USB-C)", false], ["R3 (10k)", true]]);
    fake.off("query_case");
    await letAnswer();
    expect(plansFor(fake).at(-1)).toEqual({ wall: 3, openings: ["R3"] });
    await tickAt("R3 (10k)");
    expect(plansFor(fake).at(-1)).toEqual({ wall: 3, openings: [] });
  });

  it("T-PANEL-75 tells what it takes, and what was not done or is only a guess", async () => {
    await open();
    expect(body()).toContain("To screw it together you need 1 × Cap screw M3 × 10 (ISO 4762) and 1 × Insert M3.");
    expect(body()).toContain("The heights of R1, J1 and R3 are guesses.");
    expect(body()).toContain("The case does not follow later changes of the board.");
    await tickAt(SCREWS);
    expect(body()).not.toContain("To screw it together");
  });

  it("T-PANEL-75 says at the field why it cannot be made like that", async () => {
    await open(withoutHole);
    expect(body()).toContain("Without screws nothing but its lip holds the lid.");
    await type("Walls", "0.5");
    expect([noteAt("Walls"), reasons(), canMake()]).toEqual(["Has to be from 1 to 50 mm.", [noteAt("Walls")], false]);
    expect(input("Floor and lid").value).toBe("2");
    await type("Walls", "1.5");
    expect([reasons(), canMake()]).toEqual([[], true]);
    await tickAt(SCREWS);
    expect([reasons(), canMake()]).toEqual([["Cannot be used. The board has no holes for them."], false]);
  });

  it("T-PANEL-75 takes the suggestion for a field that was emptied, and waits for one that cannot be read", async () => {
    const fake = await open();
    await type("Walls", "3");
    await type("Walls", "");
    expect([input("Walls").value, input("Walls").placeholder, canMake()]).toEqual(["", "2", true]);
    expect(plansFor(fake).at(-1)).toEqual({});
    await type("Walls", "thick");
    expect(canMake()).toBe(false);
  });

  it("T-PANEL-75 begins anew for another board, and stays with what can be changed when a board has no edge", async () => {
    const fake = await open(withOtherBoard);
    await type("Walls", "4");
    await type("Board", "Lamp");
    expect(asked(fake, "query_case").at(-1)).toEqual({ board: OTHER_BOARD, choices: {} });
    expect(input("Walls").value).toBe("2");
    expect(body()).toContain("Nothing on the board reaches its edge.");
    await changeAs(fake, "agent", [{ type: "edit_board", board: OTHER_BOARD, edits: [{ type: "set_outline", outline: { type: "none" } }] }]);
    expect([reasons(), canMake()]).toEqual([["The board has no outline: none has been drawn yet."], false]);
    await type("Board", "Blinker board");
    expect([reasons(), canMake()]).toEqual([[], true]);
  });

  it("T-PANEL-75 can be changed even if the app has nothing to suggest", async () => {
    const fake = await openProject();
    const reason = "openings cannot make way for J1, which stands out from the board on more than one side";
    fake.refuse("query_case", { code: "INVALID_ARGS", message: reason, details: { field: "openings" } });
    await submit(FORM);
    expect([input("Walls").value, input("Walls").placeholder, canMake()]).toEqual(["", "Automatic", false]);
    expect(reasons()).toEqual(["Cannot make way for J1, which stands out from the board on more than one side."]);
    fake.off("query_case");
    await type("Gap around the board", "3");
    expect([sizes()[0], sizes()[1], reasons(), canMake()]).toEqual(["3", "2", [], true]);
  });

  it("T-PANEL-75 is offered for the board that was open last, and in the list of the boards", async () => {
    await openProject(withOtherBoard);
    openDocument({ type: "board", id: OTHER_BOARD });
    await turnTo("Parts");
    await submit(FORM);
    expect(chosen("Board")).toBe("Lamp");
    press("Cancel");
    expect(screen.queryByRole("dialog")).toBeNull();
    await turnTo("Boards");
    press("More for Blinker board");
    screen.getByRole("menuitem", { name: "Make a case…" }).click();
    await settle();
    expect([chosen("Board"), optionsOf("Board")]).toEqual(["Blinker board", ["Blinker board", "Lamp"]]);
    expect(choice("Board").value).toBe(ITEMS.board);
  });

  it("T-PANEL-75 needs a board, and tells when it could not be made", async () => {
    const fake = await openProject();
    const { length } = fake.project.assemblies;
    await submit(FORM);
    fake.refuse("tool_make_case", { code: "SAVE_FAILED", message: "the disk is full", details: null });
    await submit("Make the case");
    expect([reasons(), fake.project.assemblies.length]).toEqual([["The disk is full."], length]);
    press("Cancel");
    await changeAs(fake, "agent", [{ type: "delete_board", board: ITEMS.board }]);
    expect(button(`${FORM}: needs a board`).disabled).toBe(true);
  });
});
