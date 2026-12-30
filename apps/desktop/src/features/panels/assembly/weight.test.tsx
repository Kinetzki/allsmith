import { screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { open } from "../../../../test/support/assembly";
import { withBoardInAssembly } from "../../../../test/support/boardInAssembly";
import { noteAt, reasons } from "../../../../test/support/details";
import { fill, press, submit } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import { IDS } from "../../../dev/sample";
import type { Material, Project } from "../../../shared/contract";

const PLASTIC: Material = { name: "Plastic", density: 1000 };

const panel = () => screen.getByRole("region", { name: "Weight" });
const facts = () => [...panel().querySelectorAll("dd")].map(({ textContent }) => textContent);
const texts = () => [...panel().querySelectorAll("p.ui-empty")].map(({ textContent }) => textContent);
const missing = () => [...panel().querySelectorAll("select")].map(({ labels }) => labels?.[0]?.textContent);

const NOTHING_YET = "Nothing in this assembly has a weight yet.";
const SOLID = "This is the weight of solid parts. A 3D print with a filling is lighter.";

async function show(): Promise<void> {
  press("Weight");
  await settle();
  await settle();
}

const madeOf = (material: Material, ...parts: string[]) => (project: Project) => {
  for (const part of project.parts) if (parts.includes(part.id)) part.material = material;
};

describe("T-PANEL-70 the weight of an assembly", () => {
  it("T-PANEL-70 names the parts without a material, which can be set right there", async () => {
    const fake = await open();
    await show();
    expect([texts(), missing(), facts()]).toEqual([
      [NOTHING_YET, "2 parts without a material are not counted. Set what they are made of here:"],
      ["Bracket plate", "Pin block"],
      [],
    ]);
    fill("Pin block", "Steel");
    await settle();
    await settle();
    expect(fake.project.parts.map(({ material }) => material?.name)).toEqual([undefined, "Steel"]);
    expect([texts(), missing(), facts().length]).toEqual([
      [SOLID, "1 part without a material is not counted. Set what it is made of here:"],
      ["Bracket plate"],
      2,
    ]);
    fill("Bracket plate", "Steel");
    await settle();
    await settle();
    expect([texts(), missing()]).toEqual([[SOLID], []]);
  });

  it("T-PANEL-70 follows what others change, and is closed again", async () => {
    const fake = await open(madeOf(PLASTIC, IDS.bracket, IDS.pin));
    await show();
    const [before] = facts();
    await changeAs(fake, "agent", [{ type: "delete_instance", assembly: IDS.assembly, instance: IDS.pinInstance }]);
    await settle();
    expect(facts()[0]).not.toBe(before);
    await submit("Close weight");
    expect(screen.queryByRole("region", { name: "Weight" })).toBeNull();
  });

  it("T-PANEL-70 tells that boards are not counted", async () => {
    await open((project) => {
      withBoardInAssembly(project);
      madeOf(PLASTIC, IDS.bracket, IDS.pin)(project);
    });
    await show();
    expect(texts()).toEqual([SOLID, expect.stringMatching(/^Boards and what is on them are not counted: .+\.$/)]);
  });

  it("T-PANEL-70 says why a material was refused, and why there is no weight", async () => {
    const fake = await open();
    await show();
    fake.refuse("change_apply", { code: "KERNEL_CRASH", message: "the geometry kernel crashed" });
    fill("Pin block", "Steel");
    await settle();
    expect(noteAt("Pin block")).toContain("geometry kernel crashed");
    fake.refuse("query_weight", { code: "KERNEL_TIMEOUT", message: "the geometry kernel took too long" });
    await submit("Close weight");
    await show();
    expect(reasons()).toEqual([expect.stringContaining("took too long")]);
  });
});
