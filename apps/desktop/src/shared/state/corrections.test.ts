import { describe, expect, it } from "vitest";

import { holdBackChanges } from "../../../test/support/form";
import { changeAs, openSample, settle } from "../../../test/support/open";
import type { Command } from "../contract";
import { correctInTurn } from "./corrections";
import { session } from "./session";

const name = (): string => session.get().snapshot?.project.name ?? "";
const adding = (letter: string) => (): Command => ({ type: "rename_project", name: name() + letter });

describe("corrections in turn", () => {
  it("makes each from the project as the one before has left it", async () => {
    await openSample();
    await Promise.all(["1", "2", "3"].map((letter) => correctInTurn(adding(letter), "Rename project")));
    expect(name()).toBe("Bracket123");
  });

  it("goes on after one that is refused, and says why that was", async () => {
    const fake = await openSample();
    fake.on("change_apply", () => {
      fake.off("change_apply");
      throw { code: "INVALID_ARGS", message: "It was refused.", details: null };
    });
    const refused = correctInTurn(adding("1"), "Rename project");
    const later = correctInTurn(adding("2"), "Rename project");
    expect([(await refused)?.code, await later, name()]).toEqual(["INVALID_ARGS", undefined, "Bracket2"]);
  });

  it("makes one again that somebody else has overtaken, so that their work stays", async () => {
    const fake = await openSample();
    const goOn = holdBackChanges(fake);
    const answers = ["1", "2"].map((letter) => correctInTurn(adding(letter), "Rename project"));
    await settle();
    await changeAs(fake, "agent", [{ type: "rename_project", name: "Agent" }]);
    await goOn();
    expect(name()).toBe("Agent");
    await goOn();
    await goOn();
    expect([await Promise.all(answers), name()]).toEqual([[undefined, undefined], "Agent12"]);
    expect(fake.count("change_apply")).toBe(3);
  });

  it("gives up when somebody else is always quicker", async () => {
    const fake = await openSample();
    fake.refuse("change_apply", { code: "STALE_REVISION", message: "the project is no longer at revision 1" });
    const failure = await correctInTurn(adding("1"), "Rename project");
    expect([failure?.code, fake.count("change_apply")]).toEqual(["STALE_REVISION", 10]);
  });

  it("goes on after one that could not be made, and sends nothing when there is nothing left to correct", async () => {
    const fake = await openSample();
    const broken = correctInTurn(() => {
      throw new Error("This one has a mistake.");
    }, "Rename project");
    const none = correctInTurn(() => undefined, "Rename project");
    const later = correctInTurn(adding("1"), "Rename project");
    expect([(await broken)?.message, await none, await later]).toEqual([
      "This one has a mistake.",
      undefined,
      undefined,
    ]);
    expect([name(), fake.count("change_apply")]).toEqual(["Bracket1", 1]);
  });
});
