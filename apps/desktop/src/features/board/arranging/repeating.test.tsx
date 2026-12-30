import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { AT_R1, openBoard, place, R1, R10, shownBoard, TRACK } from "../../../../test/support/boardPage";
import { component, ITEMS } from "../../../../test/support/electronics";
import type { FakeFlatRenderer } from "../../../../test/support/fakeFlatRenderer";
import { click } from "../../../../test/support/flat";
import { fill, submit, tick } from "../../../../test/support/form";
import { settle } from "../../../../test/support/open";
import type { FakeBackend } from "../../../dev/fakeBackend";
import type { BoardTool, Channels, Project } from "../../../shared/contract";
import { itemSelection } from "../../../shared/state/itemSelection";
import { session } from "../../../shared/state/session";

const TITLE = "Repeat layout for equal groups";

const R11 = `component:${ITEMS.u1}`;
const R12 = `component:${ITEMS.missing}`;

/** R1 and R10 are finished. R11 and R12 are wired like them, and both lie beside the board. */
const twoGroups = ({ circuits }: Project): void => {
  circuits[0]?.components.push(component(ITEMS.u1, "R11"), component(ITEMS.missing, "R12", { value: "1k" }));
};
const FINISHED = [place(ITEMS.r10, AT_R1[0] + 5, AT_R1[1]), twoGroups];
const R11_STANDS = place(ITEMS.u1, 30, 10, { angle: 90 });
const R12_STANDS = place(ITEMS.missing, 40, 10);

const remark = (what: string, reason: string, items: string[] = []) => ({ items, what, reason });

/** Around R1 alone there are three groups. */
const ALONE: Channels = {
  main: R1,
  groups: [
    { pairs: [[R1, R10]], differences: [remark("R10", "is 1k, and R1 is 10k")] },
    { pairs: [[R1, R11]], differences: [] },
    { pairs: [[R1, R12]], differences: [] },
  ],
  unlike: [],
  not_chosen: [],
};

const form = () => within(screen.getByRole("form", { name: TITLE }));
const submitter = () => form().getByRole<HTMLButtonElement>("button", { name: "Repeat" });
const boxes = () =>
  Object.fromEntries(
    form()
      .queryAllByRole<HTMLInputElement>("checkbox")
      .map((box) => [box.labels?.[0]?.textContent, box.indeterminate ? "some" : box.disabled ? "waits" : box.checked]),
  );
const remarksIn = (list: string) =>
  [...form().getByRole("group", { name: list }).querySelectorAll("p")].map(({ textContent }) => textContent);
const said = () => screen.getByRole("region", { name: "What was done" }).querySelector("[role=status]")?.textContent;

const asked = (fake: FakeBackend) => fake.calls.flatMap(({ command, args }) => (command === "query_channels" ? [args] : []));
const wishes = (fake: FakeBackend) =>
  fake.calls.flatMap(({ command, args }) => (command === "tool_use_on_board" ? [args.tool as BoardTool] : []));

async function select(renderer: FakeFlatRenderer, items: string[]): Promise<void> {
  for (const [index, item] of items.entries()) await click(renderer, item, { ctrlKey: index > 0 });
  await settle();
}

async function openForm(renderer: FakeFlatRenderer, items: string[]): Promise<void> {
  await select(renderer, items);
  fireEvent.click(within(screen.getByRole("toolbar", { name: "Board" })).getByRole("button", { name: "Arrange" }));
  fireEvent.click(screen.getByRole("menuitem", { name: new RegExp(`^${TITLE}`) }));
  await settle();
  await settle();
}

describe("T-BOARDUI-47 repeating a layout for equal groups", () => {
  it("T-BOARDUI-47 lists the groups that were found, with a tick each", async () => {
    const { fake, renderer } = await openBoard(...FINISHED, R11_STANDS, R12_STANDS);
    fake.on("query_channels", () => ALONE);
    await openForm(renderer, [R1, TRACK]);
    expect(asked(fake)).toEqual([{ board: ITEMS.board, components: [R1] }]);
    expect(boxes()).toEqual({ "All 3 groups": true, R10: true, R11: true, R12: true });
    expect(remarksIn("Equal groups")).toEqual(["R10 is 1k, and R1 is 10k."]);
    expect(form().queryByRole("group", { name: "Not alike" })).toBeNull();

    tick("R11");
    expect(boxes()).toEqual({ "All 3 groups": "some", R10: true, R11: false, R12: true });
    await submit("Repeat");
    tick("All 3 groups");
    await submit("Repeat");
    const wish = { type: "repeat_channel", components: [R1] };
    expect(wishes(fake)).toEqual([
      { ...wish, to: [R10, R12] },
      { ...wish, to: [R10, R11, R12] },
    ]);
    tick("All 3 groups");
    expect(form().getByText("Tick a group.")).toBeDefined();
    expect(submitter().disabled).toBe(true);
  });

  it("T-BOARDUI-47 repeats in one step, and looks for the groups again", async () => {
    const { fake, renderer } = await openBoard(...FINISHED, R11_STANDS);
    await openForm(renderer, [R1, R10]);
    expect(boxes()).toEqual({ "R11 and R12": true });
    await submit("Repeat");
    await settle();
    expect(said()).toBe("R11 is laid out like R1.1 component was moved.");
    expect(session.get().snapshot?.undo?.label).toBe("Repeat layout");
    // R10 stands 5 mm to the right of R1, and R11 is turned by 90°.
    const followed = shownBoard().placements.find(({ component }) => component === ITEMS.missing);
    expect(followed).toMatchObject({ at: [30, 15], angle: 90 });
    expect(asked(fake)).toHaveLength(2);
    await submit("Repeat");
    expect(said()).toBe("R11 is laid out like R1 already.");
  });

  it("T-BOARDUI-47 lets the user choose what stays", async () => {
    const { fake, renderer } = await openBoard(...FINISHED, R12_STANDS);
    await openForm(renderer, [R1, R10]);
    expect(boxes()).toEqual({ "R11 and R12": "waits" });
    expect(remarksIn("Equal groups")).toEqual(["R11 has no place yet."]);
    expect(form().getByText("Place one component of each group first. The others follow it.")).toBeDefined();
    expect(submitter().disabled).toBe(true);

    fill("Stays in place", "R10");
    expect(boxes()).toEqual({ "R12 and R11": true });
    expect(remarksIn("Equal groups")).toEqual([]);
    await submit("Repeat");
    expect(wishes(fake)).toEqual([{ type: "repeat_channel", components: [R1, R10], to: [R12] }]);
  });

  it("T-BOARDUI-47 names those that differ, and what was not selected", async () => {
    const { fake, renderer } = await openBoard(...FINISHED, R11_STANDS);
    const [group] = ALONE.groups;
    fake.on("query_channels", ({ components }) =>
      (components as string[]).length > 1
        ? { ...ALONE, groups: [], unlike: [remark("R11", "has nothing like R10 on LED", [R11])] }
        : { ...ALONE, groups: [group], not_chosen: [remark("R12", "has a like in every group, but was not chosen", [R12])] },
    );
    await openForm(renderer, [R1]);
    expect(form().getByText("R12 has a like in every group, but is not selected.")).toBeDefined();
    await submit("Select as well");
    expect(itemSelection.get().selected).toEqual([R1, R12]);
    await settle();
    expect([boxes(), remarksIn("Not alike")]).toEqual([{}, ["R11 has nothing like R10 on LED."]]);
    expect(form().getByText("No other group is wired like the selected components.")).toBeDefined();
    expect(submitter().disabled).toBe(true);
  });

  it("T-BOARDUI-47 says what is missing, and why nothing could be found", async () => {
    const { fake, renderer } = await openBoard(...FINISHED);
    await openForm(renderer, [R1]);
    await click(renderer, undefined);
    expect(form().getByText("Select the components of a finished group.")).toBeDefined();
    await select(renderer, [R11]);
    expect(form().getByText("Give the selected components their places first.")).toBeDefined();
    fake.refuse("query_channels", { code: "INTERNAL", message: "the app is confused" });
    await select(renderer, [R10]);
    expect(form().getByRole("alert").textContent).toBe("The app is confused.");
    expect(submitter().disabled).toBe(true);
  });
});
