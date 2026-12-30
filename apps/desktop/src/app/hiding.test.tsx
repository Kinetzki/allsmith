import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { start } from "../../test/support/app";
import { ON_BOARD, PLACE, withBoardInAssembly } from "../../test/support/boardInAssembly";
import { BOARD, ITEMS } from "../../test/support/electronics";
import { toldSince } from "../../test/support/exploded";
import type { FakeRenderer } from "../../test/support/fakeRenderer";
import { press, submit } from "../../test/support/form";
import { lendSpaces, turn } from "../../test/support/inSpace";
import { changeAs, settle } from "../../test/support/open";
import { id, IDS } from "../dev/sample";
import type { Command, Project } from "../shared/contract";
import { backend } from "../shared/ipc/backend";
import { itemSelection } from "../shared/state/itemSelection";
import { selection } from "../shared/state/selection";
import { type DocumentRef, openDocument } from "../shared/state/workspace";

const ASSEMBLY: DocumentRef = { type: "assembly", id: IDS.assembly };
const OTHER: DocumentRef = { type: "assembly", id: id(580) };
const PART: DocumentRef = { type: "part", id: IDS.bracket };
const [BRACKET, PIN, ON_PLACE] = [`${IDS.bracketInstance}/`, `${IDS.pinInstance}/`, `${PLACE}/`];
const [PLATE_BODY, PIN_BODY] = [`${BRACKET}${IDS.plate}:0`, `${PIN}${IDS.pinBody}:0`];
const REMOVE_PIN: Command = { type: "delete_instance", assembly: IDS.assembly, instance: IDS.pinInstance };

/** The same parts once more, in an assembly of their own. */
function withOtherAssembly({ assemblies }: Project): void {
  const [first] = assemblies;
  if (first) assemblies.push({ ...structuredClone(first), id: OTHER.id, name: "Other" });
}

async function openIn(document: DocumentRef): Promise<void> {
  act(() => openDocument(document));
  await settle();
  await settle();
}

async function open(document: DocumentRef, prepare?: (project: Project) => void) {
  const all = lendSpaces();
  const fake = await start(prepare ? { prepare } : {});
  await openIn(document);
  /** Those of the open panes, from left to right. */
  const renderers = () => all.filter(({ isFree }) => !isFree);
  return { fake, renderers, renderer: () => renderers()[0]! };
}

const paneAt = (index: number) => [...document.querySelectorAll<HTMLElement>(".ap-pane")][index]!;
const pictureOf = (pane: HTMLElement) => within(pane).getByRole("application", { name: "3D view" });
const picture = () => screen.getByRole("application", { name: "3D view" });

async function clickOn(renderer: FakeRenderer, body: string, at = picture()): Promise<void> {
  renderer.under = { body, kind: "face", index: 1 };
  fireEvent.pointerDown(at, { button: 0, clientX: 100, clientY: 100 });
  fireEvent.pointerUp(at, { button: 0, clientX: 100, clientY: 100 });
  await settle();
}

const key = (name: "h" | "i", target: Element | Window = window) => fireEvent.keyDown(target, { key: name });
const shiftH = () => fireEvent.keyDown(window, { key: "H", shiftKey: true });

const hiddenIn = (renderer: FakeRenderer) => renderer.last("setHidden")?.[0];
const labels = (selector: string) =>
  [...document.querySelectorAll(`${selector} button`)].map((button) => button.getAttribute("aria-label"));
/** What the list beside the picture offers to show again, and what it offers to hide. */
const closedEyes = () => labels(".pn-eye-closed");
const openEyes = () => labels(".pn-eye:not(.pn-eye-closed)");
const note = () => screen.queryByRole("button", { name: /^\d+ hidden$/ })?.textContent;

describe("T-VIEW-41 hiding parts", () => {
  it("T-VIEW-41 hides what is selected with H, forgets the selection and leaves the camera alone", async () => {
    const { renderer } = await open(ASSEMBLY);
    expect([renderer().count("setHidden"), closedEyes(), note()]).toEqual([0, [], undefined]);
    await clickOn(renderer(), PIN_BODY);
    const from = renderer().calls.length;
    key("h");
    expect(toldSince(renderer(), from)).toEqual([["setHidden", [PIN]]]);
    expect(hiddenIn(renderer())).toEqual([PIN]);
    expect(closedEyes()).toEqual(["Show Pin block 1"]);
    expect(note()).toBe("1 hidden");
    expect(selection.get()).toMatchObject({ shapes: [], feature: null });
    key("h");
    expect(hiddenIn(renderer())).toEqual([PIN]);
  });

  it("T-VIEW-41 shows only what is selected with I, and everything with Shift+H", async () => {
    const { renderer } = await open(ASSEMBLY);
    await clickOn(renderer(), PIN_BODY);
    key("i");
    expect(hiddenIn(renderer())).toEqual([BRACKET]);
    expect(closedEyes()).toEqual(["Show Bracket plate 1"]);
    expect(selection.get().shapes).toHaveLength(1);
    shiftH();
    expect(hiddenIn(renderer())).toEqual([]);
    expect([closedEyes(), note()]).toEqual([[], undefined]);
  });

  it("T-VIEW-41 hides and shows with the eye in the list", async () => {
    const { renderer } = await open(ASSEMBLY);
    press("Hide Pin block 1");
    press("Hide Bracket plate 1");
    expect(hiddenIn(renderer())).toEqual([PIN, BRACKET]);
    expect(note()).toBe("2 hidden");
    press("Show Pin block 1");
    expect(hiddenIn(renderer())).toEqual([BRACKET]);
    press("1 hidden");
    expect(hiddenIn(renderer())).toEqual([]);
    expect(openEyes()).toEqual(["Hide Bracket plate 1", "Hide Pin block 1"]);
  });

  it("T-VIEW-41 offers the same in the menu of the view, as far as there is something to do", async () => {
    const { renderer } = await open(ASSEMBLY);
    const offered = () => {
      press("Standard views, hide and show");
      const items = screen.getAllByRole<HTMLButtonElement>("menuitem").filter(({ textContent }) => /Hide|Show/.test(textContent));
      const enabled = items.filter(({ disabled }) => !disabled).map(({ textContent }) => textContent);
      press("Standard views, hide and show");
      return enabled;
    };
    expect(offered()).toEqual([]);
    await clickOn(renderer(), PIN_BODY);
    expect(offered()).toEqual(["Hide selectionH", "Show only selectionI"]);
    key("h");
    expect(offered()).toEqual(["Show everythingShift+H"]);
    press("Standard views, hide and show");
    fireEvent.click(screen.getByRole("menuitem", { name: /Show everything/ }));
    expect(hiddenIn(renderer())).toEqual([]);
  });

  it("T-VIEW-41 hides the part that is open in the list, but nothing while an H is typed in a field", async () => {
    const { renderer } = await open(ASSEMBLY);
    await submit("Pin block 1");
    key("h", screen.getByLabelText("Position X"));
    expect(renderer().count("setHidden")).toBe(0);
    key("h", screen.getByRole("button", { name: "Pin block 1" }));
    expect(hiddenIn(renderer())).toEqual([PIN]);
  });

  it("T-VIEW-41 keeps parts hidden while another assembly is shown, and the other one whole", async () => {
    const { renderer } = await open(ASSEMBLY, withOtherAssembly);
    press("Hide Pin block 1");
    await openIn(OTHER);
    expect([renderer().count("setHidden"), closedEyes(), note()]).toEqual([0, [], undefined]);
    await openIn(PART);
    await openIn(ASSEMBLY);
    expect([hiddenIn(renderer()), closedEyes(), note()]).toEqual([[PIN], ["Show Pin block 1"], "1 hidden"]);
    const names = renderer().names();
    expect(names.indexOf("setHidden")).toBeLessThan(names.indexOf("fit"));
  });

  it("T-VIEW-41 does not count a part that is gone, and hides it again when it comes back", async () => {
    const { fake, renderer } = await open(ASSEMBLY);
    press("Hide Pin block 1");
    await changeAs(fake, "agent", [REMOVE_PIN]);
    expect(note()).toBeUndefined();
    await act(() => backend.change.undo());
    await settle();
    await settle();
    expect([hiddenIn(renderer()), note()]).toEqual([[PIN], "1 hidden"]);
  });

  it("T-VIEW-41 hides a component on a board alone, and the board with all that is on it", async () => {
    const { renderer } = await open(ASSEMBLY, withBoardInAssembly);
    await clickOn(renderer(), `${ON_PLACE}${ON_BOARD.j1}:0`);
    key("h");
    expect(hiddenIn(renderer())).toEqual([`${ON_PLACE}${ON_BOARD.j1}:`]);
    expect([closedEyes(), note()]).toEqual([[], "1 hidden"]);
    press("Hide Blinker board");
    expect(hiddenIn(renderer())).toEqual([ON_PLACE]);
    press("Show Blinker board");
    expect(hiddenIn(renderer())).toEqual([]);

    await clickOn(renderer(), `${ON_PLACE}${ON_BOARD.j1}:0`);
    key("i");
    const [first, second, ...onBoard] = hiddenIn(renderer()) as string[];
    expect([first, second]).toEqual([BRACKET, PIN]);
    expect(onBoard).toContain(`${ON_PLACE}${ITEMS.board}:`);
    expect(onBoard).toContain(`${ON_PLACE}${ON_BOARD.r1}:`);
    expect(onBoard).not.toContain(`${ON_PLACE}${ON_BOARD.j1}:`);
  });

  it("T-VIEW-41 hides the bodies of a part by the step that made them", async () => {
    const { renderer } = await open(PART);
    expect(openEyes()).toEqual(["Hide Plate"]);
    press("Hide Plate");
    expect(hiddenIn(renderer())).toEqual([`${IDS.plate}:`]);
    expect(closedEyes()).toEqual(["Show Plate"]);
    shiftH();
    // The hole made the edge, but not the body.
    await clickOn(renderer(), `${IDS.plate}:0`);
    key("h");
    expect(hiddenIn(renderer())).toEqual([`${IDS.plate}:`]);
  });

  it("T-VIEW-41 hides components of a board by itself", async () => {
    const { renderer } = await open(BOARD, withBoardInAssembly);
    await turn("3D");
    await clickOn(renderer(), `${ON_BOARD.r1}:0`);
    expect(itemSelection.get().selected).toEqual([ON_BOARD.r1]);
    key("h");
    expect(hiddenIn(renderer())).toEqual([`${ON_BOARD.r1}:`]);
    expect([itemSelection.get().selected, note()]).toEqual([[], "1 hidden"]);
  });

  it("T-VIEW-41 hides only in the pane that is worked in, and the list goes with that", async () => {
    const { renderers } = await open(ASSEMBLY);
    await submit("Split the view to the right");
    await settle();
    const [left, right] = renderers();
    await clickOn(right!, PIN_BODY, pictureOf(paneAt(1)));
    key("h");
    expect([left!.count("setHidden"), hiddenIn(right!)]).toEqual([0, [PIN]]);
    expect(closedEyes()).toEqual(["Show Pin block 1"]);
    await clickOn(left!, PLATE_BODY, pictureOf(paneAt(0)));
    expect(closedEyes()).toEqual([]);
    press("Hide Bracket plate 1");
    expect([hiddenIn(left!), hiddenIn(right!)]).toEqual([[BRACKET], [PIN]]);
  });
});
