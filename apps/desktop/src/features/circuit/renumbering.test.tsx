import { act, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { letRouterWork, openPage } from "../../../test/support/circuitPage";
import { draftAs, sentLabels, sentSteps, shownCircuit, standingAt } from "../../../test/support/drawing";
import { ITEMS } from "../../../test/support/electronics";
import { click } from "../../../test/support/flat";
import { fill, press, submit, tick } from "../../../test/support/form";
import { settle } from "../../../test/support/open";
import type { Project } from "../../shared/contract";
import { undo } from "../../shared/state/session";

/** R1 stands above R2, but further to the right. */
const crossed = standingAt({ [ITEMS.r1]: [127, 120.65], [ITEMS.r2]: [101.6, 101.6] });

const dialog = () => screen.queryByRole("dialog", { name: "Renumber components" });
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const named = () => Object.fromEntries(shownCircuit().components.map(({ id, reference }) => [id, reference]));

/** The old and the new names that the dialog lists. */
const newNames = () =>
  within(screen.getByRole("table", { name: "New names" }))
    .getAllByRole<HTMLTableRowElement>("row")
    .slice(1)
    .map(({ cells }) => [...cells].map(({ textContent }) => textContent).join(" → "));

async function openDialog(prepare: (project: Project) => void = crossed) {
  const opened = await openPage(prepare);
  await submit("Renumber…");
  await settle();
  return opened;
}

describe("T-CIRCUITUI-31 renumbering a circuit", () => {
  it("T-CIRCUITUI-31 shows old and new names first, and is one step that can be undone", async () => {
    const { fake } = await openDialog();
    expect(screen.getByText(/gets another name/).textContent).toBe("1 component gets another name:");
    expect(newNames()).toEqual(["R10 → R3"]);
    expect(sentSteps(fake)).toEqual([]);
    await submit("Renumber");
    expect([sentSteps(fake), sentLabels(fake)]).toEqual([[[{ type: "renumber", order: "rows" }]], ["Renumber"]]);
    expect(named()).toEqual({ [ITEMS.r1]: "R1", [ITEMS.r2]: "R2", [ITEMS.r10]: "R3" });
    expect(dialog()).toBeNull();
    await act(undo);
    expect(named()[ITEMS.r10]).toBe("R10");
  });

  it("T-CIRCUITUI-31 goes through the columns when they are wanted", async () => {
    const { fake } = await openDialog();
    fill("Order", "In columns, from top to bottom");
    await settle();
    expect(newNames()).toEqual(["R2 → R1", "R1 → R2", "R10 → R3"]);
    await submit("Renumber");
    expect(sentSteps(fake)).toEqual([[{ type: "renumber", order: "columns" }]]);
    expect(named()).toEqual({ [ITEMS.r1]: "R2", [ITEMS.r2]: "R1", [ITEMS.r10]: "R3" });
  });

  it("T-CIRCUITUI-31 can leave all but the selected ones as they are", async () => {
    const { fake, renderer } = await openPage(({ circuits: [circuit] }) => {
      for (const component of circuit?.components ?? []) if (component.id === ITEMS.r2) component.reference = "R7";
    });
    await click(renderer, `unit:${ITEMS.r2}:1`);
    await submit("Renumber…");
    await settle();
    expect(newNames()).toEqual(["R7 → R2", "R10 → R3"]);
    tick("Only the selected one");
    await settle();
    expect(newNames()).toEqual(["R7 → R2"]);
    await submit("Renumber");
    expect(sentSteps(fake)).toEqual([[{ type: "renumber", order: "rows", components: [ITEMS.r2] }]]);
    expect(named()).toEqual({ [ITEMS.r1]: "R1", [ITEMS.r2]: "R2", [ITEMS.r10]: "R10" });
  });

  it("T-CIRCUITUI-31 says when there is nothing to do, also when others change something meanwhile", async () => {
    const { fake } = await openDialog();
    expect(button("Renumber").disabled).toBe(false);
    await draftAs(fake, "agent", [{ type: "change_component", component: ITEMS.r10, reference: "R3" }]);
    expect(screen.getByText("They are numbered in this order already.")).toBeDefined();
    expect(button("Renumber").disabled).toBe(true);
    expect(screen.queryByRole("table", { name: "New names" })).toBeNull();
  });

  it("T-CIRCUITUI-31 says why it was refused, and stays open", async () => {
    const { fake } = await openDialog();
    fake.refuse("change_draft", { code: "BOARD_BUSY", message: "The board is being routed." });
    await submit("Renumber");
    expect(screen.getByRole("alert").textContent).toBe("The board is being routed.");
    expect(dialog()).not.toBeNull();
    press("Cancel");
    expect(dialog()).toBeNull();
  });

  it("T-CIRCUITUI-31 is not there while the board is routed, or without any component", async () => {
    const { fake } = await openPage();
    await letRouterWork(fake);
    expect(button("Renumber…").disabled).toBe(true);
    act(() => void fake.router.stop());
    await settle();
    await settle();
    expect(button("Renumber…").disabled).toBe(false);
    const components = shownCircuit().components.map(({ id }) => id);
    await draftAs(fake, "agent", [{ type: "delete_components", components }]);
    expect(button("Renumber…").disabled).toBe(true);
  });
});
