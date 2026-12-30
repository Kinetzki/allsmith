import { describe, expect, it } from "vitest";

import { failedPath, fieldReason, toFailure } from "./failure";

const refused = (message: string, field?: string) =>
  toFailure({ code: "INVALID_ARGS", message, details: field === undefined ? null : { field } });

describe("failures", () => {
  it.each([
    ["there is nothing to undo", "There is nothing to undo."],
    ["currents, because no net class has one", "Currents, because no net class has one."],
    ["project.json is damaged: line 3", "project.json is damaged: line 3."],
    ["The kernel took too long.", "The kernel took too long."],
  ])("turns %j into a sentence", (message, shown) => expect(refused(message).message).toBe(shown));

  it("names only the reason beside the field it belongs to", () => {
    const failure = refused("invalid value for edits[0].to: must be a point: x and y", "edits[0].to");
    expect(fieldReason(failure)).toBe("Must be a point: x and y.");
    expect(failedPath(failure)).toEqual(["edits", "0", "to"]);
  });

  it.each([
    ["wall has to be from 1 to 50 mm", "wall", "Has to be from 1 to 50 mm."],
    ["screws cannot be used. The board has no holes for them.", "screws", "Cannot be used. The board has no holes for them."],
    ["walls are too thin", "wall", "Walls are too thin."],
  ])("leaves the field out of %j too, where the sentence begins with it", (message, field, reason) =>
    expect(fieldReason(refused(message, field))).toBe(reason),
  );

  it("keeps the whole message when no field is named", () => {
    expect(fieldReason(refused("the worker stopped: no memory"))).toBe("The worker stopped: no memory.");
    expect(failedPath(refused("the worker stopped"))).toEqual([]);
  });

  it("makes something readable of whatever else is thrown", () => {
    expect(toFailure("command not found")).toMatchObject({ code: "INTERNAL", message: "Command not found." });
    expect(toFailure(new Error("boom"))).toMatchObject({ code: "INTERNAL", message: "boom." });
    expect(toFailure(undefined)).toMatchObject({ code: "INTERNAL" });
  });
});
