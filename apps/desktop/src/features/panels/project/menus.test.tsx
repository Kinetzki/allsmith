import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { press } from "../../../../test/support/form";
import { openSample, settle } from "../../../../test/support/open";
import type { FakeBackend } from "../../../dev/fakeBackend";
import { IDS } from "../../../dev/sample";
import { useSession } from "../../../shared/state/session";
import { workspace } from "../../../shared/state/workspace";
import { FeatureTree } from "./FeatureTree";
import { ProjectBrowser } from "./ProjectBrowser";

function Lists() {
  const snapshot = useSession((state) => state.snapshot);
  const part = snapshot?.project.parts.find(({ id }) => id === IDS.bracket);
  return part ? (
    <>
      <ProjectBrowser />
      <FeatureTree part={part} state={snapshot?.parts[part.id]} onExport={() => undefined} />
    </>
  ) : null;
}

async function open(): Promise<FakeBackend> {
  const fake = await openSample();
  render(<Lists />);
  await settle();
  return fake;
}

const row = (name: string) => screen.getByRole("button", { name }).closest("li")!;
const entry = (label: string) => screen.getByRole<HTMLButtonElement>("menuitem", { name: label });
const isGrey = (name: string) => row(name).classList.contains("pn-off");
const sent = (fake: FakeBackend) => fake.applied.map(({ commands }) => commands);
const steps = (fake: FakeBackend) => fake.project.parts[0]!.features.map(({ name }) => name);

async function choose(name: string, label: string): Promise<void> {
  press(`More for ${name}`);
  fireEvent.click(entry(label));
  await settle();
}

describe("T-PANEL-66 the menu of a step", () => {
  it("T-PANEL-66 switches it off, which makes it grey, and on again", async () => {
    const fake = await open();
    const asked = { type: "switch_feature", part: IDS.bracket, feature: IDS.hole };
    await choose("Hole 1", "Switch off");
    expect([isGrey("Hole 1"), isGrey("Plate")]).toEqual([true, false]);
    expect(row("Hole 1").textContent).toContain("Switched off.");
    expect(screen.getByRole("region", { name: "Steps" })).toBeDefined();
    await choose("Hole 1", "Switch on");
    expect([isGrey("Hole 1"), row("Hole 1").querySelector(".pn-note")]).toEqual([false, null]);
    expect(sent(fake)).toEqual([[{ ...asked, off: true }], [{ ...asked, off: false }]]);
  });

  it("T-PANEL-66 leaves the steps that need it grey as well, and says because of what", async () => {
    await open();
    await choose("Sketch 1", "Switch off");
    expect(["Sketch 1", "Plate", "Sketch 2", "Hole 1"].map(isGrey)).toEqual([true, true, false, true]);
    expect(row("Plate").textContent).toContain("Off, because Sketch 1 is switched off.");
    expect(row("Hole 1").textContent).toContain("Off, because Sketch 1 is switched off.");
    press("More for Plate");
    expect(entry("Switch off").disabled).toBe(false);
  });

  it.each([
    ["Plate", "Move up", IDS.outline, ["Plate", "Sketch 1", "Sketch 2", "Hole 1"]],
    ["Plate", "Move down", IDS.hole, ["Sketch 1", "Sketch 2", "Plate", "Hole 1"]],
    ["Sketch 2", "Move down", null, ["Sketch 1", "Plate", "Hole 1", "Sketch 2"]],
  ] as const)("T-PANEL-66 moves %s with %s", async (name, label, before, order) => {
    const fake = await open();
    const feature = fake.project.parts[0]!.features.find((step) => step.name === name)?.id;
    await choose(name, label);
    expect(sent(fake)).toEqual([[{ type: "move_feature", part: IDS.bracket, feature, before }]]);
    expect(steps(fake)).toEqual(order);
  });

  it("T-PANEL-66 moves nothing past the ends of the list", async () => {
    await open();
    const canMove = (name: string) => {
      press(`More for ${name}`);
      const can = ["Move up", "Move down"].map((label) => !entry(label).disabled);
      press(`More for ${name}`);
      return can;
    };
    expect([canMove("Sketch 1"), canMove("Sketch 2"), canMove("Hole 1")]).toEqual([[false, true], [true, true], [true, false]]);
  });

  it("T-PANEL-66 says why a step has to stay where it is", async () => {
    const fake = await open();
    const reason = "it has to stay behind Sketch 1, which it needs";
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: `before: ${reason}`, details: { field: "before" } });
    await choose("Plate", "Move up");
    expect(screen.getByRole("alert").textContent).toBe("It has to stay behind Sketch 1, which it needs.");
    expect(steps(fake)).toEqual(["Sketch 1", "Plate", "Sketch 2", "Hole 1"]);
  });
});

describe("T-PANEL-66 the menu of a part", () => {
  it("T-PANEL-66 duplicates it and opens the copy", async () => {
    const fake = await open();
    await choose("Bracket plate", "Duplicate");
    expect(fake.project.parts.map(({ name }) => name)).toEqual(["Bracket plate", "Bracket plate copy", "Pin block"]);
    const copy = fake.project.parts[1]!.id;
    expect(sent(fake)).toEqual([[{ type: "duplicate_part", part: IDS.bracket, id: copy, name: "" }]]);
    expect(workspace.get().document).toEqual({ type: "part", id: copy });
  });
});
