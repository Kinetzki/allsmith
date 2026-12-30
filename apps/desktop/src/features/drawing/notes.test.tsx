import { fireEvent, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import { fill, press, submit } from "../../../test/support/form";
import { settle } from "../../../test/support/open";
import { openSheet, sizeWindow } from "../../../test/support/sheet";
import { id, IDS } from "../../dev/sample";
import type { DimensionTarget, Drawing, DrawingSheet, Note, NoteKind } from "../../shared/contract";
import { backend } from "../../shared/ipc/backend";
import { selectedItem } from "./editor";

beforeEach(sizeWindow);

const edge = (name: string): DimensionTarget => ({ instance: null, shape: { kind: "edge", name, neighbors: [] } });
/** On the sheet, their middles are at (100, 155) and (140, 130). */
const [TOP_EDGE, RIGHT_EDGE] = [`${IDS.plate}/top/2`, `${IDS.plate}/top/1`];
/** The view "Top" has its centre there. */
const [CENTRE_X, CENTRE_Y] = [100, 130];
const NOTE = id(960);

const text = (words: string): NoteKind => ({ type: "text", text: words });
const MARK: NoteKind = { type: "surface", removal: "required", ra: 1.6 };

type Sheet = Awaited<ReturnType<typeof openSheet>>;

/** Begins with one note. */
const having =
  (note: Partial<Note>) =>
  (drawing: Drawing): void => {
    drawing.notes = [{ id: NOTE, at: [30, 60], kind: text("Deburr all edges"), ...note }];
  };
const ON_TOP_EDGE = { view: IDS.topView, on: edge(TOP_EDGE), at: [50, 60] } satisfies Partial<Note>;

const isPressed = (name: string) => screen.getByRole("button", { name }).getAttribute("aria-pressed") === "true";
const hint = ({ container }: Sheet) => container.querySelector(".dw-hint")?.textContent;
const valueOf = (label: string) => screen.getByLabelText<HTMLInputElement>(label).value;
const isDisabled = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name }).disabled;
const shapesOf = ({ find }: Sheet, note: string = NOTE) => find(`[data-note="${note}"]`);
const pathsIn = (place: Element, name: string) => [...place.querySelectorAll(name)].map((path) => path.getAttribute("d"));
const select = (sheet: Sheet) => sheet.clickAt(0, 0, shapesOf(sheet));

async function pick({ clickAt, find }: Sheet, name: string): Promise<void> {
  await clickAt(0, 0, find(`[data-edge="${name}"]`));
}

/** The note that the last change adds or edits. */
function lastSent({ sent }: Sheet): Note {
  const command = sent().at(-1)?.[0];
  if (command?.type !== "add_note" && command?.type !== "edit_note") throw new Error("No note was changed.");
  return command.note;
}

describe("T-DRAWUI-12 adding notes", () => {
  it("T-DRAWUI-12 a text stands on the sheet where one clicks", async () => {
    const sheet = await openSheet();
    press("Note");
    await settle();
    expect([isPressed("Note"), isPressed("Surface mark")]).toEqual([true, false]);
    expect(document.activeElement).toBe(screen.getByLabelText("Text"));
    expect([hint(sheet), isDisabled("Place in the corner")]).toEqual(["Enter the text in the panel.", true]);
    await sheet.clickAt(30, 60);
    expect(sheet.sent()).toEqual([]);

    fill("Text", "Deburr all edges");
    expect(hint(sheet)).toBe("Pick an edge to point to, or click where the note goes.");
    await sheet.clickAt(30, 60);
    expect(sheet.sent()).toEqual([
      [{ type: "add_note", drawing: IDS.drawing, note: { id: "#1", at: [30, 60], kind: text("Deburr all edges") } }],
    ]);
    expect(isPressed("Select")).toBe(true);
    expect(screen.getByRole("region", { name: "Note" })).toBeDefined();
    const shown = sheet.find("[data-note]");
    expect([shown.getAttribute("aria-label"), shown.classList.contains("dw-selected")]).toEqual([
      "Note: Deburr all edges",
      true,
    ]);
  });

  it("T-DRAWUI-12 it points at the edge that is picked first, and belongs to the view of that edge", async () => {
    const sheet = await openSheet();
    press("Note");
    fill("Text", "Break this edge");
    await settle();
    await pick(sheet, RIGHT_EDGE);
    await pick(sheet, TOP_EDGE);
    expect(sheet.container.querySelectorAll(".dw-edge-picked")).toHaveLength(1);
    expect(hint(sheet)).toBe("Click where the note goes.");
    await sheet.clickAt(150, 190);
    expect(lastSent(sheet)).toEqual({ id: "#1", ...ON_TOP_EDGE, kind: text("Break this edge") });
    const shown = sheet.find("[data-note]");
    expect(pathsIn(shown, ".dw-dimension-lines")[0]).toBe("M147 188.25L100 155");
    expect(pathsIn(shown, ".dw-arrows")).toHaveLength(1);
  });

  it("T-DRAWUI-12 an edge that is picked twice is dropped again", async () => {
    const sheet = await openSheet();
    press("Note");
    fill("Text", "Glue here");
    await settle();
    await pick(sheet, TOP_EDGE);
    await pick(sheet, TOP_EDGE);
    await sheet.clickAt(150, 190);
    expect(lastSent(sheet)).toEqual({ id: "#1", at: [150, 190], kind: text("Glue here") });
  });

  it("T-DRAWUI-12 a text stands where one clicks, also close to its edge", async () => {
    const sheet = await openSheet();
    press("Note");
    fill("Text", "Glue here");
    await settle();
    await pick(sheet, TOP_EDGE);
    await sheet.clickAt(110, 157);
    expect(lastSent(sheet)).toMatchObject({ ...ON_TOP_EDGE, at: [10, 27] });
  });

  it("T-DRAWUI-12 ten lines stand below each other", async () => {
    const lines = Array.from({ length: 10 }, (_, index) => `${index + 1}. Step`);
    const sheet = await openSheet();
    press("Note");
    fill("Text", lines.join("\n"));
    await sheet.clickAt(30, 100);
    expect(lastSent(sheet).kind).toEqual(text(lines.join("\n")));
    const rows = [...sheet.find("[data-note]").querySelectorAll("text")];
    expect(rows.map((row) => row.textContent)).toEqual(lines);
    expect(rows.map((row) => Number(/ ([\d.]+)\)/.exec(row.getAttribute("transform")!)![1]))).toEqual(
      lines.map((_, index) => expect.closeTo(96.5 - 5.6 * index)),
    );
  });

  it("T-DRAWUI-12 a mark can be placed again and again", async () => {
    const sheet = await openSheet();
    press("Surface mark");
    await settle();
    expect([isPressed("Note"), isPressed("Surface mark"), valueOf("Roughness Ra")]).toEqual([false, true, "3.2"]);
    fill("Roughness Ra", "0.8");
    fill("Material", "Must not be taken off");
    await pick(sheet, TOP_EDGE);
    await sheet.clickAt(150, 190);
    const kind = { type: "surface", removal: "not_allowed", ra: 0.8 };
    expect(lastSent(sheet)).toEqual({ id: "#1", ...ON_TOP_EDGE, kind });
    expect([isPressed("Surface mark"), hint(sheet)]).toEqual([
      true,
      "Pick an edge to point to, or click where the mark goes.",
    ]);
    await sheet.clickAt(30, 60);
    expect(lastSent(sheet)).toEqual({ id: "#1", at: [30, 60], kind });
    const [first] = sheet.container.querySelectorAll("[data-note]");
    expect([first!.getAttribute("aria-label"), first!.querySelectorAll("circle").length]).toEqual(["Note: Ra 0.8", 1]);
    press("Done");
    expect(isPressed("Select")).toBe(true);
  });

  it("T-DRAWUI-12 a mark can stand right on its edge", async () => {
    const sheet = await openSheet();
    const edgeAt = () => sheet.find(`[data-edge="${TOP_EDGE}"]`);
    press("Surface mark");
    await settle();
    await sheet.clickAt(80, 155, edgeAt());
    expect([sheet.sent(), hint(sheet)]).toEqual([[], "Click where the mark goes, on the edge or beside it."]);
    await sheet.clickAt(110, 157, edgeAt());
    expect(lastSent(sheet)).toMatchObject({ ...ON_TOP_EDGE, at: [10, 25] });

    await pick(sheet, RIGHT_EDGE);
    await pick(sheet, TOP_EDGE);
    await sheet.clickAt(110, 160);
    expect(lastSent(sheet)).toMatchObject({ ...ON_TOP_EDGE, at: [10, 30] });
  });

  it.each(["0", "0.0009", "1001", "fine", "-1", ""])("T-DRAWUI-12 a mark needs a roughness, and not %j", async (typed) => {
    const sheet = await openSheet();
    press("Surface mark");
    fill("Roughness Ra", typed);
    fireEvent.blur(screen.getByLabelText("Roughness Ra"));
    expect(hint(sheet)).toBe("Enter the roughness in the panel.");
    expect(screen.queryByText("Enter a number from 0.001 to 1000.") !== null).toBe(typed !== "");
    await sheet.clickAt(30, 60);
    expect(sheet.sent()).toEqual([]);
  });

  it("T-DRAWUI-12 notes can be placed without the pointer", async () => {
    const sheet = await openSheet();
    press("Note");
    fill("Text", "Deburr all edges");
    await submit("Place in the corner");
    expect(lastSent(sheet).at).toEqual([32, 188]);
    press("Surface mark");
    await settle();
    await pick(sheet, TOP_EDGE);
    await submit("Place beside the view");
    expect(lastSent(sheet)).toMatchObject({ view: IDS.topView, at: [156 - CENTRE_X, 159 - CENTRE_Y] });
  });

  it("T-DRAWUI-12 the outline of what comes follows the pointer", async () => {
    const sheet = await openSheet();
    const outline = () => sheet.container.querySelector("path.dw-ghost")?.getAttribute("d") ?? null;
    press("Note");
    sheet.move([40, 50]);
    expect(outline()).toBeNull();
    fill("Text", "Two\nlines");
    sheet.move([50, 60]);
    expect(outline()).toMatch(/^M50 60L[\d.]+ 60L[\d.]+ 50\.9L50 50\.9L50 60$/);
    press("Surface mark");
    sheet.move([50, 60]);
    expect(outline()).toBe("M47.1 65L50 60L56.1 70.5L70 70.5");
  });

  it("T-DRAWUI-12 a refused note keeps its tool and its text", async () => {
    const sheet = await openSheet();
    press("Note");
    fill("Text", "Deburr all edges");
    sheet.fake.refuse("change_apply", { code: "INVALID_ARGS", message: "note.kind.text must have at most 10 lines" });
    await sheet.clickAt(30, 60);
    expect(screen.getByRole("alert").textContent).toBe("note.kind.text must have at most 10 lines.");
    expect([isPressed("Note"), valueOf("Text")]).toEqual([true, "Deburr all edges"]);
    sheet.fake.on("change_apply", (args) => sheet.fake.applyAsUser(args));
    await sheet.clickAt(30, 60);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(lastSent(sheet).at).toEqual([30, 60]);
  });
});

describe("T-DRAWUI-12 moving, changing and deleting notes", () => {
  it.each([
    ["on the sheet", {}, [40, 70]],
    ["in a view", ON_TOP_EDGE, [60, 70]],
  ])("T-DRAWUI-12 a note %s is dragged, as one change", async (_, note, at) => {
    const sheet = await openSheet(having(note));
    await sheet.drag([35, 58], [45, 68], shapesOf(sheet));
    expect(sheet.sent()).toEqual([[{ type: "edit_note", drawing: IDS.drawing, note: { ...lastSent(sheet), at } }]]);
    expect(lastSent(sheet)).toMatchObject({ id: NOTE, ...note, at });
  });

  it("T-DRAWUI-12 its arrow stays at the edge while the text is on its way", async () => {
    const sheet = await openSheet(having(ON_TOP_EDGE));
    const shown = () => shapesOf(sheet);
    const placed = () => shown().querySelector("g")!.getAttribute("transform");
    const line = () => pathsIn(shown(), ".dw-dimension-lines")[0];
    expect([placed(), line()]).toEqual(["translate(0 0)", "M147 188.25L100 155"]);
    sheet.down([150, 188], shown());
    sheet.move([160, 178], shown());
    expect([placed(), line()]).toEqual(["translate(10 -10)", "M157 178.25L100 155"]);
    await sheet.up([160, 178], shown());
    expect(lastSent(sheet).at).toEqual([60, 50]);
  });

  it("T-DRAWUI-12 a mark that stands on a line is dragged from where it is seen", async () => {
    const sheet = await openSheet(having({ ...ON_TOP_EDGE, at: [0, 26.5], kind: MARK }));
    const { revision, sheet: drawn } = (await backend.query.drawing(IDS.drawing)) as DrawingSheet;
    const [{ outcome }] = drawn.views as [DrawingSheet["sheet"]["views"][number]];
    if (outcome.type !== "drawn") throw new Error(outcome.reason);
    outcome.notes[0]!.at = [100, 155];
    sheet.fake.on("drawing_render", () => ({ revision: revision + 1, sheet: drawn }));
    sheet.fake.change("agent", [{ type: "rename_project", name: "New" }]);
    await settle();
    await settle();
    await sheet.drag([100, 160], [110, 180], shapesOf(sheet));
    expect(lastSent(sheet).at).toEqual([10, 45]);
  });

  it("T-DRAWUI-12 its text is changed in the panel", async () => {
    const sheet = await openSheet(having(ON_TOP_EDGE));
    await select(sheet);
    expect(screen.getByText("It moves along with the view Top.")).toBeDefined();
    expect([valueOf("Text"), isDisabled("Apply")]).toEqual(["Deburr all edges", true]);
    fill("Text", " ");
    expect(isDisabled("Apply")).toBe(true);
    fill("Text", "Break all edges");
    await submit("Apply");
    expect(sheet.sent()).toEqual([
      [{ type: "edit_note", drawing: IDS.drawing, note: { id: NOTE, ...ON_TOP_EDGE, kind: text("Break all edges") } }],
    ]);
    expect([valueOf("Text"), isDisabled("Apply")]).toEqual(["Break all edges", true]);
  });

  it("T-DRAWUI-12 so are the values of a mark", async () => {
    const sheet = await openSheet(having({ kind: MARK }));
    await select(sheet);
    expect(screen.getByRole("region", { name: "Surface mark" })).toBeDefined();
    expect(screen.queryByText(/moves along/)).toBeNull();
    fill("Roughness Ra", "");
    expect(isDisabled("Apply")).toBe(true);
    fill("Roughness Ra", "12.5");
    fill("Material", "May be taken off");
    await submit("Apply");
    expect(lastSent(sheet).kind).toEqual({ type: "surface", removal: "either", ra: 12.5 });
  });

  it("T-DRAWUI-12 its arrow is taken away, and the note stays in its view", async () => {
    const sheet = await openSheet(having(ON_TOP_EDGE));
    await select(sheet);
    await submit("Take the arrow away");
    const { view, at } = ON_TOP_EDGE;
    expect(JSON.parse(JSON.stringify(lastSent(sheet)))).toEqual({ id: NOTE, view, at, kind: text("Deburr all edges") });
    expect(screen.queryByRole("button", { name: "Take the arrow away" })).toBeNull();
    expect(screen.getByRole("button", { name: "Point to an edge" })).toBeDefined();
  });

  it("T-DRAWUI-12 a note on the sheet points to an edge later, without moving", async () => {
    const sheet = await openSheet(having({}));
    await select(sheet);
    press("Point to an edge");
    await settle();
    expect(hint(sheet)).toBe("Pick the edge that the note points to.");
    await sheet.clickAt(250, 60);
    expect(sheet.sent()).toEqual([]);
    await pick(sheet, RIGHT_EDGE);
    expect(sheet.sent()).toEqual([[{ type: "edit_note", drawing: IDS.drawing, note: lastSent(sheet) }]]);
    expect(lastSent(sheet)).toMatchObject({
      id: NOTE,
      view: IDS.topView,
      on: edge(RIGHT_EDGE),
      at: [30 - CENTRE_X, 60 - CENTRE_Y],
    });
    expect([isPressed("Select"), selectedItem()]).toEqual([true, { type: "note", id: NOTE }]);
    expect(screen.getByRole("region", { name: "Note" })).toBeDefined();
  });

  it("T-DRAWUI-12 it is deleted by its button or by the key", async () => {
    for (const deleteIt of [() => press("Delete note"), () => fireEvent.keyDown(window, { key: "Delete" })]) {
      const sheet = await openSheet(having({}));
      await select(sheet);
      deleteIt();
      await settle();
      expect(sheet.sent()).toEqual([[{ type: "delete_note", drawing: IDS.drawing, note: NOTE }]]);
      expect(sheet.container.querySelector("[data-note]")).toBeNull();
      expect(selectedItem()).toBeNull();
      document.body.innerHTML = "";
    }
  });
});

describe("T-DRAWUI-12 notes that lost their edge", () => {
  const LOST = { view: IDS.topView, on: edge("gone"), at: [50, 60] } satisfies Partial<Note>;
  const REASON = "the referenced shape no longer exists";

  it("T-DRAWUI-12 stand out, are listed, and can be repaired", async () => {
    const sheet = await openSheet(having(LOST));
    const shown = shapesOf(sheet);
    expect(shown.classList).toContain("dw-dangling");
    expect(shown.getAttribute("aria-label")).toBe("Note that points to nothing: Deburr all edges");
    expect([shown.querySelector("title")!.textContent, shown.querySelectorAll(".dw-arrows").length]).toEqual([REASON, 0]);
    expect([...shown.querySelectorAll("text")].map(({ textContent }) => textContent)).toEqual(["?", "Deburr all edges"]);

    press(`Note "Deburr all edges": ${REASON}`);
    expect(screen.getByRole("alert").textContent).toBe(
      `It points to nothing: ${REASON}. Point it to another edge, or take its arrow away.`,
    );
    press("Point to another edge");
    await settle();
    await pick(sheet, TOP_EDGE);
    expect(lastSent(sheet)).toMatchObject({ on: edge(TOP_EDGE), at: [50, 60] });
    expect(screen.queryByRole("alert")).toBeNull();
    expect(shapesOf(sheet).classList).not.toContain("dw-dangling");
  });

  it("T-DRAWUI-12 are named by the beginning of a long text", async () => {
    await openSheet(having({ ...LOST, kind: text(`${"Long words ".repeat(6)}\nand more`) }));
    expect(screen.getByRole("button", { name: `Note "Long words Long words Long words Long w…": ${REASON}` })).toBeDefined();
  });
});

describe("T-DRAWUI-12 notes that somebody else changes", () => {
  const byAgent = async ({ fake }: Sheet, note: Note | null) => {
    const command = note
      ? ({ type: "edit_note", drawing: IDS.drawing, note } as const)
      : ({ type: "delete_note", drawing: IDS.drawing, note: NOTE } as const);
    fake.change("agent", [command]);
    await settle();
    await settle();
  };

  it("T-DRAWUI-12 show what they say now, also in the panel", async () => {
    const sheet = await openSheet(having({}));
    await select(sheet);
    fill("Text", "Half typed");
    await byAgent(sheet, { id: NOTE, at: [80, 70], kind: text("Half typed") });
    expect(valueOf("Text")).toBe("Half typed");
    await byAgent(sheet, { id: NOTE, at: [80, 70], kind: text("By the agent") });
    expect(valueOf("Text")).toBe("By the agent");
    expect(shapesOf(sheet).textContent).toBe("By the agent");
  });

  it("T-DRAWUI-12 keep what is being typed when only their place changes", async () => {
    const sheet = await openSheet(having({}));
    await select(sheet);
    fill("Text", "Half typed");
    await byAgent(sheet, { id: NOTE, at: [80, 70], kind: text("Deburr all edges") });
    expect(valueOf("Text")).toBe("Half typed");
    await submit("Apply");
    expect(lastSent(sheet)).toEqual({ id: NOTE, at: [80, 70], kind: text("Half typed") });
  });

  it("T-DRAWUI-12 leave the panel when they are deleted, and an arrow finds nothing to begin at", async () => {
    const sheet = await openSheet(having({}));
    await select(sheet);
    press("Point to an edge");
    await settle();
    await byAgent(sheet, null);
    await pick(sheet, TOP_EDGE);
    expect(sheet.sent()).toEqual([]);
    press("Cancel");
    expect(screen.queryByRole("region", { name: "Note" })).toBeNull();
    expect(screen.getByRole("region", { name: "Sheet" })).toBeDefined();
  });
});
