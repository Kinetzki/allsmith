import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { reasons } from "../../../../test/support/details";
import { sentEdits, sentLabels, sentSteps, shownCircuit } from "../../../../test/support/drawing";
import { CIRCUIT, circuit, ITEMS, onPage, page } from "../../../../test/support/electronics";
import { open } from "../../../../test/support/flat";
import { fill, holdBackChanges, press, submit } from "../../../../test/support/form";
import { settle } from "../../../../test/support/open";
import { id } from "../../../dev/sample";
import type { Page, Project, Size } from "../../../shared/contract";
import { undo } from "../../../shared/state/session";

const HOSTILE = '<img src=x onerror="alert(1)">';

const nav = () => screen.getByRole("navigation", { name: "Pages" });
const tabs = () => within(nav()).getAllByRole("button").map(({ textContent }) => textContent);
const tab = (name: string) => within(nav()).getByRole("button", { name });
const openTab = () => nav().querySelector("[aria-current=page]")?.textContent;
const menu = () => screen.getByRole("button", { name: /^Main: / });
const trash = () => screen.getByRole<HTMLButtonElement>("button", { name: "Delete page" });

/** The first click of a double click counts 1, the second one 2. */
async function clickTrash(count = 1): Promise<void> {
  fireEvent.click(trash(), { detail: count });
  await settle();
  await settle();
}

/** The entries of the menu, or only those with a mark. */
function entries(isMarked = false): (string | null)[] {
  const all = [...screen.getByRole("menu").querySelectorAll("[role^=menuitem]")];
  return all.filter((entry) => !isMarked || entry.getAttribute("aria-checked") === "true").map((entry) => entry.textContent);
}

async function choose(entry: string): Promise<void> {
  fireEvent.click(menu());
  fireEvent.click(within(screen.getByRole("menu")).getByText(entry));
  await settle();
  await settle();
}

const pages = (...all: Page[]) => (project: Project) => {
  project.circuits[0] = circuit(ITEMS.circuit, "One", { pages: all });
};
const sized = (size: Size) => pages(page(ITEMS.mainPage, "Main", { size }), page(ITEMS.powerPage, "Power"));
const changedPage = (change: object) => ({ type: "change_page", page: ITEMS.mainPage, ...change });

describe("T-CIRCUITUI-05: a web view whose scrolling answers with a promise", () => {
  it("opens one page after the other", async () => {
    await open(CIRCUIT);
    expect(nav().scrollIntoView()).toBeInstanceOf(Promise);
    for (const name of ["Power", "Main"]) {
      fireEvent.click(tab(name));
      await settle();
      expect(openTab()).toBe(name);
    }
  });
});

describe("T-CIRCUITUI-01: adding pages", () => {
  it("opens the new one, as large as the last, with one change that undo takes back", async () => {
    const { fake } = await open(CIRCUIT, pages(page(ITEMS.mainPage, "Main"), page(ITEMS.powerPage, "Power", { size: [420, 594] })));
    await submit("New page");
    await settle();
    expect(tabs()).toEqual(["Main", "Power", "Page 3"]);
    expect(openTab()).toBe("Page 3");
    const nothing = { wires: [], labels: [], supplies: [], texts: [] };
    const added = { id: expect.any(String) as string, name: "Page 3", size: [420, 594], ...nothing };
    expect(sentEdits(fake)).toEqual([[{ type: "add_page", page: added }]]);
    expect(fake.applied[0]?.label).toBe("Add page");
    await act(undo);
    expect(tabs()).toEqual(["Main", "Power"]);
    expect(openTab()).toBe("Main");
  });

  it("is always possible, and never gives a name twice", async () => {
    await open(CIRCUIT, pages(page(ITEMS.mainPage, "Page 2")));
    expect(tabs()).toEqual(["Page 2"]);
    await submit("New page");
    await settle();
    await submit("New page");
    await settle();
    expect(tabs()).toEqual(["Page 2", "Page 3", "Page 4"]);
  });

  it("waits for the last one", async () => {
    const { fake } = await open(CIRCUIT);
    const next = holdBackChanges(fake);
    press("New page");
    press("New page");
    expect(tabs()).toEqual(["Main", "Power"]);
    await next();
    await settle();
    expect(tabs()).toEqual(["Main", "Power", "Page 3"]);
    expect(fake.applied).toHaveLength(1);
  });

  it("says why when it is refused", async () => {
    const { fake } = await open(CIRCUIT);
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: "there are 200 pages already" });
    await submit("New page");
    await settle();
    expect(reasons()).toEqual(["There are 200 pages already."]);
    expect(openTab()).toBe("Main");
  });
});

describe("T-CIRCUITUI-01: naming a page", () => {
  const input = () => within(nav()).getByRole<HTMLInputElement>("textbox");
  const type = (text: string, key: string) => {
    fireEvent.change(input(), { target: { value: text } });
    fireEvent.keyDown(input(), { key });
  };

  it.each([
    ["a double click", () => fireEvent.doubleClick(tab("Main"))],
    ["F2", () => fireEvent.keyDown(tab("Main"), { key: "F2" })],
    ["the menu", () => choose("Rename")],
  ])("begins with %s", async (_, begin) => {
    const { fake } = await open(CIRCUIT);
    await begin();
    expect(document.activeElement).toBe(input());
    expect([input().value, input().selectionStart, input().selectionEnd]).toEqual(["Main", 0, 4]);
    type(` ${HOSTILE} `, "Enter");
    await settle();
    expect(sentSteps(fake)).toEqual([[changedPage({ name: HOSTILE })]]);
    expect(sentLabels(fake)).toEqual(["Rename page"]);
    expect(tabs()).toEqual([HOSTILE, "Power"]);
    expect(nav().querySelector("img")).toBeNull();
  });

  it.each([
    ["Escape", "Other"],
    ["Enter", "Main"],
    ["Enter", "  "],
  ])("changes nothing with %s after %j", async (key, typed) => {
    const { fake } = await open(CIRCUIT);
    fireEvent.doubleClick(tab("Main"));
    type(typed, key);
    await settle();
    expect(tabs()).toEqual(["Main", "Power"]);
    expect(sentSteps(fake)).toEqual([]);
  });

  it("says over the page why a name was refused", async () => {
    const { fake } = await open(CIRCUIT);
    fake.refuse("change_draft", { code: "INVALID_ARGS", message: "The app does not want it." });
    fireEvent.doubleClick(tab("Main"));
    type("Other", "Enter");
    await settle();
    expect(reasons()).toEqual(["The app does not want it."]);
    expect(tabs()).toEqual(["Main", "Power"]);
  });
});

describe("T-CIRCUITUI-01: the size of a page", () => {
  it.each<[string, Size, string, string[]]>([
    ["a usual paper", [297, 210], "Main: A4, wide", ["A4", "Wide"]],
    ["one that stands upright", [215.9, 279.4], "Main: Letter, upright", ["Letter", "Upright"]],
    ["any other", [300, 304.8], "Main: 300 × 304.8\u00a0mm", ["Own size…", "Upright"]],
    ["one as high as wide", [200, 200], "Main: 200 × 200\u00a0mm", ["Own size…"]],
  ])("is shown for %s", async (_, size, name, marked) => {
    await open(CIRCUIT, sized(size));
    expect(menu().getAttribute("aria-label")).toBe(name);
    fireEvent.click(menu());
    expect(entries(true)).toEqual(marked);
    const papers = ["A5", "A4", "A3", "A2", "A1", "A0", "Letter", "Own size…"];
    expect(entries()).toEqual([...papers, "Upright", "Wide", "Rename"]);
  });

  it.each<[string, Size, Size]>([
    ["A5", [297, 210], [210, 148]],
    ["A3", [297, 210], [420, 297]],
    ["A3", [210, 297], [297, 420]],
    ["A2", [297, 210], [594, 420]],
    ["A1", [210, 297], [594, 841]],
    ["A0", [297, 210], [1189, 841]],
    ["Letter", [297, 210], [279.4, 215.9]],
    ["A4", [200, 200], [297, 210]],
    ["Upright", [297, 210], [210, 297]],
    ["Wide", [300, 304.8], [304.8, 300]],
  ])("becomes %s with one change, and keeps its direction", async (entry, from, to) => {
    const { fake } = await open(CIRCUIT, sized(from));
    await choose(entry);
    expect(sentSteps(fake)).toEqual([[changedPage({ size: to })]]);
    expect(sentLabels(fake)).toEqual(["Change page size"]);
    expect(shownCircuit().pages[0]?.size).toEqual(to);
    await act(undo);
    expect(shownCircuit().pages[0]?.size).toEqual(from);
  });

  it.each<[string, Size]>([
    ["A4", [297, 210]],
    ["Wide", [297, 210]],
    ["Upright", [200, 200]],
  ])("is not sent again: %s", async (entry, size) => {
    const { fake } = await open(CIRCUIT, sized(size));
    await choose(entry);
    expect(sentSteps(fake)).toEqual([]);
  });

  it("can be typed, in the units of the project or others", async () => {
    const { fake } = await open(CIRCUIT);
    await choose("Own size…");
    expect(screen.getByRole("dialog", { name: "Page size" })).toBeDefined();
    expect([screen.getByLabelText<HTMLInputElement>("Width").value, screen.getByLabelText<HTMLInputElement>("Height").value]).toEqual([
      "297",
      "210",
    ]);
    fill("Width", "300");
    fill("Height", "12 in");
    await submit("Set size");
    await settle();
    expect(sentSteps(fake)).toEqual([[changedPage({ size: [300, 304.8] })]]);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(menu().textContent).toBe("300 × 304.8\u00a0mm");
  });

  it("is asked for until it can be read and the app takes it", async () => {
    const { fake } = await open(CIRCUIT);
    await choose("Own size…");
    fill("Width", "wide");
    await submit("Set size");
    expect(reasons()).toEqual(["Enter a length."]);
    expect(sentSteps(fake)).toEqual([]);
    fill("Width", "2001");
    await submit("Set size");
    expect(reasons()).toEqual(["Must be above 0 and at most 2000 mm."]);
    await submit("Cancel");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(menu().textContent).toBe("A4, wide");
  });
});

describe("T-CIRCUITUI-01: deleting a page", () => {
  /** R1 and R2 stand on the main page, R10 on the other one. Here R2 stands on both. */
  const withUnitElsewhere = ({ circuits }: Project) => {
    circuits[0]?.components[1]?.units.push(onPage(ITEMS.powerPage, 10, 10, 2));
  };
  const step = (page: string) => ({ type: "delete_page", page });
  const references = () => shownCircuit().components.map(({ reference }) => reference);

  it.each<[string, (project: Project) => void, string, string[]]>([
    ["all that stand only there", () => undefined, "2 components go with it.", ["R10"]],
    ["all but those with units elsewhere", withUnitElsewhere, "1 component goes with it.", ["R10", "R2"]],
  ])("asks first, and takes %s along", async (_, prepare, question, left) => {
    const { fake } = await open(CIRCUIT, prepare);
    await clickTrash();
    const dialog = screen.getByRole("dialog", { name: 'Delete "Main"?' });
    expect(dialog.querySelector("p")?.textContent).toBe(question);
    expect(document.activeElement?.textContent).toBe("Cancel");
    await submit("Cancel");
    expect([tabs(), sentSteps(fake)]).toEqual([["Main", "Power"], []]);
    await clickTrash();
    fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Delete page" }));
    await settle();
    await settle();
    expect(sentSteps(fake)).toEqual([[step(ITEMS.mainPage)]]);
    expect(sentLabels(fake)).toEqual(["Delete page"]);
    expect([tabs(), openTab(), references()]).toEqual([["Power"], "Power", left]);
    await act(undo);
    expect([tabs(), references()]).toEqual([["Main", "Power"], ["R10", "R2", "R1"]]);
  });

  it("says when all of its components stay, because they have units on other pages", async () => {
    await open(CIRCUIT, ({ circuits }) => {
      for (const { units } of circuits[0]?.components ?? []) units.push(onPage(ITEMS.powerPage, 10, 10, 2));
    });
    await clickTrash();
    expect(screen.getByRole("dialog").querySelector("p")?.textContent).toBe(
      "All components on it have units on other pages as well, and stay there.",
    );
  });

  it("asks nothing when there are no components on it", async () => {
    const extra = page(id(503), "Extra", { texts: [] });
    const { fake } = await open(CIRCUIT, ({ circuits }) => circuits[0]?.pages.unshift(extra));
    await clickTrash();
    expect(sentSteps(fake)).toEqual([[step(extra.id)]]);
    expect(tabs()).toEqual(["Main", "Power"]);
  });
});

describe("T-CIRCUITUI-15: the trash beside the paper size", () => {
  it("is locked for the only page, and says why", async () => {
    const { fake } = await open(CIRCUIT, pages(page(ITEMS.mainPage, "Main")));
    expect([trash().disabled, trash().title]).toEqual([true, "The only page cannot be deleted"]);
    await clickTrash();
    expect(sentSteps(fake)).toEqual([]);
    await submit("New page");
    await settle();
    expect([trash().disabled, trash().title]).toEqual([false, "Delete page"]);
  });

  it("deletes one page at a double click, although the next one is open by then", async () => {
    const empty = [503, 504].map((number) => page(id(number), `Empty ${number}`));
    const { fake } = await open(CIRCUIT, ({ circuits }) => circuits[0]?.pages.unshift(...empty));
    await clickTrash(1);
    expect([tabs(), openTab()]).toEqual([["Empty 504", "Main", "Power"], "Empty 504"]);
    await clickTrash(2);
    expect(tabs()).toEqual(["Empty 504", "Main", "Power"]);
    expect(sentSteps(fake)).toHaveLength(1);
  });
});
