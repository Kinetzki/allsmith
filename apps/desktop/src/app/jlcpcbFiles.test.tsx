import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { answer, choose, dialog, onlyElectronics, start, text } from "../../test/support/app";
import { BOARD, CIRCUIT } from "../../test/support/electronics";
import { turnTo } from "../../test/support/form";
import { problem, spoil, TOUCHING } from "../../test/support/problems";
import type { FakeBackend } from "../dev/fakeBackend";
import type { CopperToOrder, Exported, Problem } from "../shared/contract";

const EXPORT = "Export for JLCPCB…";
const FOLDER = "C:\\Projects\\Bracket\\board JLCPCB";
const ASKED = { target: BOARD, format: "jlcpcb", despiteProblems: false };
const ANYWAY = { ...ASKED, despiteProblems: true };

const exported = (fake: FakeBackend) => fake.calls.filter(({ command }) => command === "exchange_export").map(({ args }) => args);
const question = () => screen.queryByRole("dialog");
const title = () => within(dialog()).getByRole("heading", { level: 2 }).textContent;
const headings = () => within(dialog()).queryAllByRole("heading", { level: 3 }).map(({ textContent }) => textContent);

async function openBoard(ofBoard: Problem[] = []): Promise<FakeBackend> {
  const fake = await start({ prepare: onlyElectronics() });
  await spoil(fake, CIRCUIT, []);
  await spoil(fake, BOARD, ofBoard);
  await turnTo("Boards");
  return fake;
}

/** Goes on with the list of parts as it is. */
async function exportAll(): Promise<void> {
  await choose(EXPORT);
  await answer("Export…");
}

const ONE_OUNCE: CopperToOrder = { outer: { thickness: 0.035, ounces: 1 }, inner: null };

function finishWith(fake: FakeBackend, content: Partial<Exported>): void {
  const files: Exported = {
    path: FOLDER,
    unknown_heights: [],
    boxes: [],
    left_out: [],
    without_number: [],
    by_hand: [],
    copper: ONE_OUNCE,
    too_fine: { total: 0, worst: [] },
    switched_off: [],
    ...content,
  };
  fake.on("exchange_export", () => files);
}

describe("T-BOARDUI-09 exporting for JLCPCB", () => {
  it("T-BOARDUI-09 is offered for an open board only", async () => {
    await start({ prepare: onlyElectronics() });
    const isOffered = () => {
      fireEvent.click(screen.getByRole("button", { name: "File" }));
      const entry = screen.getByText(EXPORT).closest("button");
      fireEvent.click(screen.getByRole("button", { name: "File" }));
      return entry?.disabled === false;
    };
    expect(isOffered()).toBe(false);
    await turnTo("Boards");
    expect(isOffered()).toBe(true);
  });

  it("T-BOARDUI-09 says where the files are, what has no order number, and what to check", async () => {
    const fake = await openBoard();
    finishWith(fake, { without_number: ["C7", "R1", "R2", "R10"] });
    await exportAll();
    expect(exported(fake)).toEqual([ASKED]);
    expect(title()).toBe("The files for JLCPCB are ready");
    expect(headings()).toEqual(["Copper", "Without an order number: C7, R1 and 2 more", "Before you pay"]);
    const said = dialog().textContent;
    expect(said).toContain(FOLDER);
    expect(said).toContain("Choose their parts on JLCPCB's page. Or give them the field LCSC Part # with a number such as C25804");
    expect(said).toContain("Check that each part lies on its pads, with pin 1 and plus at their marks.");
    expect(said).toContain("give its component the field JLCPCB turn");
    await answer("Close");
    expect(question()).toBeNull();
  });

  it("T-BOARDUI-09 speaks of one component as of one", async () => {
    const fake = await openBoard();
    finishWith(fake, { without_number: ["U1"] });
    await exportAll();
    expect(headings()[1]).toBe("Without an order number: U1");
    expect(dialog().textContent).toContain("Choose its part on JLCPCB's page. Or give it the field");
  });

  it("T-BOARDUI-09 says nothing of order numbers when all are there", async () => {
    const fake = await openBoard();
    finishWith(fake, {});
    await exportAll();
    expect(headings()).toEqual(["Copper", "Before you pay"]);
    expect(dialog().textContent).not.toContain("LCSC");
  });

  it("T-BOARDUI-09 asks before a board with errors is exported", async () => {
    const fake = await openBoard([TOUCHING]);
    await choose(EXPORT);
    expect(title()).toBe("This board has 1 error");
    await answer("Export anyway");
    await answer("Export…");
    expect(exported(fake)).toEqual([ANYWAY]);
    expect(title()).toBe("The files for JLCPCB are ready");
  });

  it("T-BOARDUI-09 lets the user choose another folder for a refused one, still despite the errors", async () => {
    const fake = await openBoard([TOUCHING]);
    await choose(EXPORT);
    fake.refuse("exchange_export", { code: "FILE_EXISTS", message: `${FOLDER} exists already` });
    await answer("Export anyway");
    await answer("Export…");
    expect(title()).toBe("The files for JLCPCB are not saved yet");
    expect(within(dialog()).getByRole("alert").textContent).toBe(`${FOLDER} exists already.`);
    fake.off("exchange_export");
    await answer("Choose another folder…");
    expect(exported(fake)).toEqual([ANYWAY, ANYWAY]);
    expect(title()).toBe("The files for JLCPCB are ready");
  });

  it("T-BOARDUI-09 names a component whose turn is no angle, and does not blame the folder", async () => {
    const fake = await openBoard();
    const message = 'U1 has the JLCPCB turn "left", which is not an angle in degrees';
    fake.refuse("exchange_export", { code: "INVALID_ARGS", message, details: { reference: "U1" } });
    await exportAll();
    expect(question()).toBeNull();
    expect(text("alert")).toContain(`${message}.`);
  });

  it("T-BOARDUI-09 says nothing when no folder is chosen", async () => {
    const fake = await openBoard();
    fake.on("exchange_export", () => null);
    const before = [text("status"), text("alert")];
    await exportAll();
    expect(question()).toBeNull();
    expect([text("status"), text("alert")]).toEqual(before);
  });
});

describe("T-BOARDUI-20 the parts that the user solders", () => {
  const names = (amount: number) => Array.from({ length: amount }, (_, index) => `R${index + 1}`);

  it.each<[string, string[], string | null]>([
    ["none", [], null],
    ["one", ["C24"], "C24"],
    ["three", ["C24", "J1", "J2"], "C24, J1 and J2"],
    ["20", names(20), `${names(19).join(", ")} and R20`],
    ["21", names(21), `${names(19).join(", ")} and 2 more`],
  ])("T-BOARDUI-20 are named for the user to buy: %s", async (_, by_hand, said) => {
    finishWith(await openBoard(), { by_hand });
    await exportAll();
    const heading = within(dialog()).queryByRole("heading", { name: "You buy and solder yourself" });
    expect(heading?.nextElementSibling?.textContent ?? null).toBe(said);
  });

  it("T-BOARDUI-20 are not asked for again with another folder", async () => {
    const fake = await openBoard();
    fake.refuse("exchange_export", { code: "FILE_EXISTS", message: `${FOLDER} exists already` });
    await exportAll();
    fake.off("exchange_export");
    await answer("Choose another folder…");
    expect(title()).toBe("The files for JLCPCB are ready");
  });
});

describe("T-BOARDUI-18 the copper of a board for JLCPCB", () => {
  const said = () => (dialog().textContent ?? "").replaceAll("\u00a0", " ");
  const listed = () => within(dialog()).queryAllByRole("listitem").map(({ textContent }) => textContent);
  const narrow = (amount: number) =>
    Array.from({ length: amount }, (_, index) => problem({ items: [`track:${index}`], text: `the track of N${index} is too narrow` }));

  async function exportWith(content: Partial<Exported>): Promise<void> {
    finishWith(await openBoard(), content);
    await exportAll();
  }

  const outer = { thickness: 0.035, ounces: 1 };
  const none = { thickness: 0.2, ounces: null };
  it.each<[string, CopperToOrder, string[]]>([
    ["two layers", { outer, inner: null }, ["choose 1 oz copper."]],
    ["four layers", { outer, inner: { thickness: 0.0175, ounces: 0.5 } }, ["choose 1 oz copper outside and 0.5 oz inside."]],
    ["two layers with nothing as thick", { outer: none, inner: null }, ["JLCPCB has no copper as thick as the 200 µm that this board has."]],
    [
      "four layers with nothing as thick inside",
      { outer, inner: { thickness: 0.105, ounces: null } },
      ["choose 1 oz copper outside.", "JLCPCB has no copper as thick as the 105 µm that this board has inside."],
    ],
  ])("T-BOARDUI-18 is named as the weight to choose for %s", async (_, copper, sentences) => {
    await exportWith({ copper });
    for (const one of sentences) expect(said()).toContain(one);
    expect(said().includes("On the order page, choose")).toBe(sentences.some((one) => one.startsWith("choose")));
    expect(said().includes("JLCPCB has no copper")).toBe(sentences.some((one) => one.startsWith("JLCPCB")));
    expect(said().includes("another manufacturer")).toBe(said().includes("JLCPCB has no copper"));
    expect(said()).not.toContain("too fine");
  });

  it("T-BOARDUI-18 says once what to do when JLCPCB has nothing as thick, and for which copper the places are", async () => {
    await exportWith({ copper: { outer: none, inner: none }, too_fine: { total: 27, worst: narrow(20) } });
    expect(said()).toContain("as thick as the 200 µm that this board has outside.JLCPCB has no copper as thick as the 200 µm that this board has inside.");
    expect(said().split("Take thinner copper in Board setup > Layers, or another manufacturer.")).toHaveLength(2);
    expect(headings()).toEqual(["Copper", "27 places are too fine for the copper that JLCPCB has", "Before you pay"]);
  });

  it("T-BOARDUI-18 speaks of the copper that there is as well when only one side has nothing as thick", async () => {
    await exportWith({ copper: { outer, inner: none }, too_fine: { total: 1, worst: narrow(1) } });
    expect(headings()[1]).toBe("1 place is too fine for the copper that JLCPCB has");
  });

  it.each<[string, number | null, number | null | undefined, boolean]>([
    ["1 oz", 1, undefined, false],
    ["1 oz with 0.5 oz inside", 1, 0.5, false],
    ["1 oz with 1 oz inside", 1, 1, false],
    ["2 oz", 2, undefined, true],
    ["1 oz with 2 oz inside", 1, 2, true],
    ["1 oz with nothing as thick inside", 1, null, true],
  ])("T-BOARDUI-18 advises thinner copper only if it can be etched finer, with %s", async (_, outside, inside, isAdvised) => {
    const inner = inside === undefined ? null : { thickness: 0.035, ounces: inside };
    await exportWith({ copper: { outer: { thickness: 0.035, ounces: outside }, inner }, too_fine: { total: 1, worst: narrow(1) } });
    const advice = isAdvised ? ", or choose thinner copper in Board setup > Layers" : "";
    expect(said()).toContain(`Make these tracks and gaps wider${advice}. To see each of them in the list of problems, raise the smallest values in Board setup > Rules.`);
  });

  it.each([
    [1, "1 place is too fine for this copper", 1, null],
    [5, "5 places are too fine for this copper", 5, null],
    [6, "6 places are too fine for this copper", 5, "and 1 more"],
    [300, "300 places are too fine for this copper", 5, "and 295 more"],
  ])("T-BOARDUI-18 has %d places that are too fine, the worst first", async (total, heading, shown, more) => {
    await exportWith({ too_fine: { total, worst: narrow(Math.min(total, 20)) } });
    expect(title()).toBe("The files for JLCPCB are ready");
    expect(headings()).toEqual(["Copper", heading, "Before you pay"]);
    expect(listed()).toEqual(Array.from({ length: shown }, (_, index) => `The track of N${index} is too narrow.`));
    expect(within(dialog()).queryByText(/^and \d+ more$/)?.textContent ?? null).toBe(more);
  });
});
