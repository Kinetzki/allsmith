import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { doubleClick, holdBackChanges, pick, press, submit, turnTo } from "../../../../test/support/form";
import { openSample, settle } from "../../../../test/support/open";
import type { FakeBackend } from "../../../dev/fakeBackend";
import { IDS } from "../../../dev/sample";
import type { FailureCode, FeatureStatus } from "../../../shared/contract";
import { selection } from "../../../shared/state/selection";
import { useSession } from "../../../shared/state/session";
import { workspace } from "../../../shared/state/workspace";
import { FeatureTree } from "./FeatureTree";
import { HistoryControls } from "./HistoryControls";
import { ModeTabs } from "./ModeTabs";
import { ProjectBrowser } from "./ProjectBrowser";

const HOSTILE = '<img src=x onerror="alert(1)"><b>Bold</b>';

function Tree() {
  const snapshot = useSession((state) => state.snapshot);
  const [part] = snapshot?.project.parts ?? [];
  return part ? (
    <>
      <HistoryControls run={(work) => void work()} />
      <ModeTabs />
      <ProjectBrowser />
      <FeatureTree part={part} state={snapshot?.parts[part.id]} onExport={() => undefined} />
    </>
  ) : null;
}

const failed = (code: FailureCode, message: string): FeatureStatus => ({ type: "failed", code, message });

async function open(statuses: [string, FeatureStatus][] = []) {
  const fake = await openSample();
  for (const [step, status] of statuses) await setStatus(fake, step, status);
  render(<Tree />);
  await settle();
  return fake;
}

async function setStatus(fake: FakeBackend, step: string, status: FeatureStatus) {
  fake.statuses.set(step, status);
  await fake.emit({ type: "saved", revision: fake.revision });
}

const row = (name: string) => screen.getByRole("button", { name }).closest("li")!;

describe("T-PANEL-01 broken steps", () => {
  it("T-PANEL-01 marks a failed step and the ones skipped after it, each with its reason", async () => {
    await open([
      [IDS.plate, failed("REF_LOST", "The profile is not closed.")],
      [IDS.hole, { type: "skipped", blocked_by: IDS.plate }],
    ]);
    expect(screen.getByRole("region", { name: "Steps, 1 failed" })).toBeDefined();
    expect(row("Plate").className).toContain("pn-failed");
    expect(within(row("Plate")).getByText("The profile is not closed.")).toBeDefined();
    expect(row("Hole 1").className).toContain("pn-skipped");
    expect(row("Hole 1").textContent).toContain("Not built, because Plate failed.");
    expect(row("Sketch 2").className).not.toMatch(/pn-(failed|skipped)/);
  });

  it("T-PANEL-01 shows what the user should know about a step that was built, but not as an error", async () => {
    await open([[IDS.plate, { type: "ok", under_constrained: [], remark: "2 open shells were left out" }]]);
    expect(within(row("Plate")).getByText("2 open shells were left out.")).toBeDefined();
    expect(row("Plate").className).not.toMatch(/pn-(failed|skipped)/);
    expect(screen.getByRole("region", { name: "Steps" })).toBeDefined();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it.each(["KERNEL_CRASH", "KERNEL_TIMEOUT"] as const)("T-PANEL-01 builds a step again that ended in %s", async (code) => {
    const fake = await open([[IDS.hole, failed(code, "The geometry engine stopped.")]]);
    const before = fake.project.parts[0]?.features.find(({ id }) => id === IDS.hole)?.kind;
    fake.on("change_apply", ({ commands }) => {
      fake.statuses.delete(IDS.hole);
      return fake.change("user", commands as never);
    });
    await submit("Try again");
    expect(fake.applied).toEqual([
      { commands: [{ type: "edit_feature", part: IDS.bracket, feature: IDS.hole, kind: before }], label: "Try Hole 1 again" },
    ]);
    expect(row("Hole 1").className).not.toContain("pn-failed");
    expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  });

  it("T-PANEL-01 builds a sketch again without changing it", async () => {
    const fake = await open([[IDS.holeSketch, failed("KERNEL_TIMEOUT", "The geometry engine took too long.")]]);
    const before = structuredClone(fake.project);
    await submit("Try again");
    expect(fake.applied[0]?.commands).toEqual([
      {
        type: "edit_sketch",
        part: IDS.bracket,
        sketch: IDS.holeSketch,
        edits: [{ type: "set_plane", plane: { type: "xy", offset: 12 } }],
      },
    ]);
    expect(fake.project).toEqual(before);
  });

  it("T-PANEL-01 keeps a step flagged and says why when it fails again", async () => {
    const fake = await open([[IDS.hole, failed("KERNEL_CRASH", "The geometry engine stopped.")]]);
    fake.refuse("change_apply", { code: "KERNEL_CRASH", message: "the geometry kernel crashed" });
    await submit("Try again");
    expect(row("Hole 1").className).toContain("pn-failed");
    expect(within(row("Hole 1")).getByRole("alert").textContent).toBe("It failed again: The geometry kernel crashed.");
    expect(within(row("Hole 1")).getByRole<HTMLButtonElement>("button", { name: "Try again" }).disabled).toBe(false);
  });

  it.each(["BUILD_FAILED", "REF_LOST", "REF_AMBIGUOUS", "KERNEL_UNAVAILABLE"] as const)(
    "T-PANEL-01 offers no retry after %s, where it could not help",
    async (code) => {
      await open([[IDS.hole, failed(code, "It failed.")]]);
      expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
    },
  );
});

describe("T-PANEL-02 the step list", () => {
  it("T-PANEL-02 renames, deletes and opens steps", async () => {
    const fake = await open();
    press("Rename Plate");
    const field = screen.getByRole("textbox", { name: "New name for Plate" });
    fireEvent.change(field, { target: { value: "  Base  " } });
    fireEvent.keyDown(field, { key: "Enter" });
    await settle();
    press("Delete Hole 1");
    await settle();
    expect(fake.applied.map(({ commands }) => commands)).toEqual([
      [{ type: "rename_feature", part: IDS.bracket, feature: IDS.plate, name: "Base" }],
      [{ type: "delete_feature", part: IDS.bracket, feature: IDS.hole }],
    ]);
    press("Edit Base");
    expect(workspace.get().task).toEqual({ type: "edit_feature", feature: IDS.plate });
    press("Edit Sketch 1");
    expect(workspace.get().task).toEqual({ type: "sketch", feature: IDS.outline });
  });

  it("T-PANEL-23 deletes one step at a double click, although the next one has moved up by then", async () => {
    const fake = await open();
    const steps = within(screen.getByRole("list", { name: "Steps of Bracket plate" }));
    await doubleClick(() => steps.getAllByRole("button", { name: /^Delete / })[0]);
    expect(fake.applied.map(({ commands }) => commands)).toEqual([
      [{ type: "delete_feature", part: IDS.bracket, feature: IDS.outline }],
    ]);
    expect(row("Plate")).toBeDefined();
  });

  it("T-PANEL-02 selects the step it opens in place of a picked face", async () => {
    await open();
    await pick(IDS.bracket, "face", 1);
    press("Edit Sketch 1");
    expect(selection.get()).toMatchObject({ feature: IDS.outline, shapes: [] });
  });

  it("T-PANEL-02 sends no rename for an unchanged, empty or cancelled name", async () => {
    const fake = await open();
    for (const [value, key] of [["Plate", "Enter"], ["   ", "Enter"], ["Other", "Escape"]] as const) {
      press("Rename Plate");
      const field = screen.getByRole("textbox", { name: "New name for Plate" });
      fireEvent.change(field, { target: { value } });
      fireEvent.keyDown(field, { key });
      await settle();
    }
    expect(fake.applied).toEqual([]);
  });

  it("T-PANEL-02 works from the keyboard", async () => {
    const fake = await open();
    const plate = screen.getByRole("button", { name: "Plate" });
    plate.focus();
    fireEvent.keyDown(plate, { key: "ArrowDown" });
    expect(document.activeElement?.textContent).toBe("Sketch 2");
    fireEvent.keyDown(plate, { key: "Delete" });
    await settle();
    expect(fake.applied[0]?.commands).toEqual([{ type: "delete_feature", part: IDS.bracket, feature: IDS.plate }]);
  });

  it("T-PANEL-02 shows why a step could not be deleted", async () => {
    const fake = await open();
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: "Plate is used by Hole 1" });
    press("Delete Plate");
    await settle();
    expect(screen.getByRole("alert").textContent).toBe("Plate is used by Hole 1.");
    expect(row("Plate")).toBeDefined();
  });
});

describe("T-PANEL-03 names from files", () => {
  it("T-PANEL-03 shows markup in names, messages and undo labels as literal text", async () => {
    const fake = await openSample((project) => {
      project.name = HOSTILE;
      for (const document of [...project.parts, ...project.assemblies, ...project.drawings]) document.name = HOSTILE;
      for (const step of project.parts[0]?.features ?? []) step.name = HOSTILE;
    });
    fake.statuses.set(IDS.plate, failed("BUILD_FAILED", HOSTILE));
    fake.change("agent", [{ type: "rename_project", name: HOSTILE }], HOSTILE);
    const { container } = render(<Tree />);
    await settle();
    expect(screen.getAllByText(HOSTILE).length).toBeGreaterThanOrEqual(6);
    expect(screen.getByText(`${HOSTILE}.`)).toBeDefined();
    expect(screen.getByRole("button", { name: `Undo "${HOSTILE}" by an agent` })).toBeDefined();
    for (const mode of ["Parts", "Assemblies", "Drawings"] as const) {
      await turnTo(mode);
      expect(within(screen.getByRole("region", { name: mode })).getAllByText(HOSTILE)).not.toEqual([]);
      expect(container.querySelector("img, b")).toBeNull();
    }
  });
});

describe("the project list", () => {
  it("adds documents under a free name and opens them", async () => {
    const fake = await open();
    press("New part");
    await settle();
    press("New part");
    await settle();
    expect(fake.applied.map(({ commands: [command] }) => command)).toMatchObject([
      { type: "add_part", name: "Part 1" },
      { type: "add_part", name: "Part 2" },
    ]);
    expect(workspace.get().document).toEqual({ type: "part", id: fake.project.parts.at(-1)?.id });
  });

  it("adds one document when the button is pressed twice in a row", async () => {
    const fake = await open();
    press("New part");
    press("New part");
    await settle();
    expect(fake.applied).toHaveLength(1);
  });

  it("renames the project", async () => {
    const fake = await open();
    press("Rename Bracket");
    const field = screen.getByRole("textbox", { name: "New name for Bracket" });
    fireEvent.change(field, { target: { value: "Gearbox" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await settle();
    expect(fake.applied.map(({ commands }) => commands)).toEqual([[{ type: "rename_project", name: "Gearbox" }]]);
    expect(screen.getByRole("region", { name: "Project Gearbox" })).toBeDefined();
  });

  it("does not open a new part over what the user has opened meanwhile", async () => {
    const fake = await open();
    const answerNext = holdBackChanges(fake);
    press("New part");
    await turnTo("Assemblies");
    await answerNext();
    expect(fake.revision).toBe(2);
    expect(workspace.get().document).toEqual({ type: "assembly", id: IDS.assembly });
  });

  it("selects a step without opening it", async () => {
    await open();
    press("Plate");
    expect(selection.get().feature).toBe(IDS.plate);
    expect(workspace.get().task).toEqual({ type: "none" });
  });
});
