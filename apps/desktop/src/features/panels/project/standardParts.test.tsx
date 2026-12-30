import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { noteAt } from "../../../../test/support/details";
import { fill, press, submit } from "../../../../test/support/form";
import { openSample, settle } from "../../../../test/support/open";
import { chosen, input, optionsOf } from "../../../../test/support/partForm";
import type { Project } from "../../../shared/contract";
import { workspace } from "../../../shared/state/workspace";
import { ProjectBrowser } from "./ProjectBrowser";

const MM = "\u00a0mm";

async function open(change?: (project: Project) => void) {
  const fake = await openSample(change);
  render(<ProjectBrowser />);
  await settle();
  press("Standard part");
  return fake;
}

const isShown = (label: string) => screen.queryByLabelText(label) !== null;
const wish = () => ["Kind", "Size", "Length"].filter(isShown).map(chosen);
const rows = () => screen.getAllByRole("listitem").map(({ textContent }) => textContent);

async function add(): Promise<void> {
  await submit("Add the part");
  await settle();
}

describe("T-PANEL-69 a standard part", () => {
  it("T-PANEL-69 is added in the chosen size and length, and opened", async () => {
    const fake = await open();
    expect(wish()).toEqual(["Cap screw (ISO 4762)", "M3", `10${MM}`]);
    fill("Size", "M4");
    fill("Length", `16${MM}`);
    await add();
    const part = fake.project.parts.at(-1);
    expect(part?.name).toBe("Cap screw M4 × 16 (ISO 4762)");
    expect(workspace.get().document).toEqual({ type: "part", id: part?.id });
    expect(rows()).toContain("Cap screw M4 × 16 (ISO 4762)");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(fake.calls.filter(({ command }) => command === "tool_add_standard_part").map(({ args }) => args)).toEqual([
      { kind: "cap_screw", size: "M4", length: 16 },
    ]);
  });

  it("T-PANEL-69 is opened instead of made again if the project has it", async () => {
    const fake = await open();
    await add();
    const { document } = workspace.get();
    const { length } = fake.project.parts;
    press("Standard part");
    fill("Length", `12${MM}`);
    await add();
    expect(fake.project.parts).toHaveLength(length + 1);
    press("Standard part");
    await add();
    expect([fake.project.parts.length, workspace.get().document]).toEqual([length + 1, document]);
  });

  it("T-PANEL-69 comes only in sizes that its kind has", async () => {
    await open();
    expect(optionsOf("Kind")).toEqual([
      "Cap screw (ISO 4762)",
      "Button head screw (ISO 7380-1)",
      "Countersunk screw (ISO 10642)",
      "Hexagon screw (ISO 4017)",
      "Nut (ISO 4032)",
      "Washer (ISO 7089)",
      "Insert",
      "Standoff",
    ]);
    fill("Size", "M1.6");
    expect(wish()).toEqual(["Cap screw (ISO 4762)", "M1.6", `10${MM}`]);
    fill("Kind", "Button head screw (ISO 7380-1)");
    expect([optionsOf("Size"), chosen("Size")]).toEqual([["M3", "M4", "M5", "M6", "M8", "M10"], "M3"]);
    fill("Kind", "Washer (ISO 7089)");
    expect(wish()).toEqual(["Washer (ISO 7089)", "M1.6"]);
    fill("Kind", "Insert");
    expect([optionsOf("Size"), isShown("Length")]).toEqual([["M2", "M2.5", "M3", "M4", "M5", "M6"], false]);
  });

  it("T-PANEL-69 takes the usual length that is nearest to the wanted one", async () => {
    const fake = await open();
    fill("Size", "M10");
    expect(chosen("Length")).toBe(`16${MM}`);
    fill("Size", "M3");
    expect(chosen("Length")).toBe(`10${MM}`);
    fill("Kind", "Nut (ISO 4032)");
    await add();
    expect(fake.calls.at(-1) && fake.project.parts.at(-1)?.name).toBe("Nut M3 (ISO 4032)");
  });

  it("T-PANEL-69 can have a length of its own, and says at the field why one is refused", async () => {
    const fake = await open((project) => (project.units = "inches"));
    fill("Length", "Own length");
    expect(input("Own length").value).toBe("0.3937");
    fill("Own length", "0");
    await add();
    expect(noteAt("Own length")).toBe("Has to be above 0 and at most 1000 mm.");
    expect(screen.getAllByRole("alert")).toHaveLength(1);
    fill("Own length", "long");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Add the part" }).disabled).toBe(true);
    fill("Own length", "12.5 mm");
    expect(screen.queryByRole("alert")).toBeNull();
    await add();
    expect(fake.project.parts.at(-1)?.name).toBe("Cap screw M3 × 12.5 (ISO 4762)");
  });

  it("T-PANEL-69 is not made when the user thinks otherwise, and tells why it is refused", async () => {
    const fake = await open();
    const { length } = fake.project.parts;
    press("Cancel");
    expect(screen.queryByRole("dialog")).toBeNull();
    press("Standard part");
    fake.refuse("tool_add_standard_part", { code: "SAVE_FAILED", message: "the disk is full", details: null });
    await add();
    expect(screen.getByRole("alert").textContent).toBe("The disk is full.");
    expect(fake.project.parts).toHaveLength(length);
  });
});
