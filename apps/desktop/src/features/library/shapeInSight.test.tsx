import { screen } from "@testing-library/react";
import { expect, it } from "vitest";

import { openLibrary } from "../../../test/support/libraryWindow";
import { settle } from "../../../test/support/open";
import type { ShapeInSight } from "../../shared/contract";

it.each<[string, ShapeInSight, string]>([
  ["its own", { type: "own" }, "3D shape: its own"],
  [
    "that of a similar one",
    { type: "similar", name: "Package_SO:SOIC-8" },
    "3D shape: that of Package_SO:SOIC-8, where only the pad below differs",
  ],
  ["one to be chosen", { type: "missing", similar: 1 }, "3D shape: none, but 1 similar one can be chosen in the project"],
  ["several to be chosen", { type: "missing", similar: 4 }, "3D shape: none, but 4 similar ones can be chosen in the project"],
  ["none", { type: "missing", similar: 0 }, "3D shape: none, so it gets a simple body"],
  ["nothing to be shown", { type: "nothing" }, "3D shape: none, because nothing stands on the board for it"],
])("T-LIBRARYUI-09 says in the search which 3D shape a footprint would get: %s", async (_, answer, expected) => {
  const { fake } = await openLibrary("footprint", "", (backend) => backend.on("library_shape", () => answer));
  await settle();
  expect(screen.getByText(/^3D shape: /).textContent).toBe(expected);
  expect(fake.count("library_shape")).toBe(1);
});

it("T-LIBRARYUI-09 asks for no 3D shape of a symbol", async () => {
  const { fake } = await openLibrary("symbol");
  await settle();
  expect(fake.count("library_shape")).toBe(0);
  expect(screen.queryByText(/^3D shape: /)).toBeNull();
});
