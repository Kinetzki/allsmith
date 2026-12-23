import { act, render } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { camera, onScreen } from "../../../test/support/fakeRenderer";
import { openSample, settle } from "../../../test/support/open";
import { IDS } from "../../dev/sample";
import type { Project } from "../../shared/contract";
import { selectFeature } from "../../shared/state/selection";
import { session } from "../../shared/state/session";
import { IdleSketches } from "./IdleSketches";

async function show(prepare?: (project: Project) => void) {
  await openSample(prepare);
  const { snapshot } = session.get();
  const part = snapshot!.project.parts[0]!;
  const { container } = render(<IdleSketches part={part} state={snapshot!.parts[part.id]} camera={camera} />);
  await settle();
  return () => [...container.querySelectorAll<SVGElement>("[data-sketch]")];
}

const only = (...kept: string[]) => (project: Project) => {
  project.parts[0]!.features = project.parts[0]!.features.filter(({ id }) => kept.includes(id));
};

describe("T-SKETCHUI-01 finished sketches", () => {
  it("T-SKETCHUI-01 stay visible where they were drawn until a step uses them", async () => {
    const shown = await show(only(IDS.outline));
    expect(shown().map(({ dataset }) => dataset.sketch)).toEqual([IDS.outline]);
    const { clientX, clientY } = onScreen(80, 50);
    const corner = `${clientX.toFixed(2)} ${clientY.toFixed(2)}`;
    expect([...shown()[0]!.querySelectorAll("path")].filter((path) => path.getAttribute("d")?.includes(corner))).toHaveLength(2);
  });

  it("T-SKETCHUI-01 make way for the solid, but come back while selected", async () => {
    const shown = await show();
    expect(shown()).toEqual([]);
    act(() => selectFeature(IDS.outline));
    expect(shown().map(({ dataset }) => dataset.sketch)).toEqual([IDS.outline]);
    act(() => selectFeature(IDS.plate));
    expect(shown()).toEqual([]);
  });

  it("T-SKETCHUI-01 are left out while their face is unknown", async () => {
    const shown = await show((project) => {
      only(IDS.outline)(project);
      const [outline] = project.parts[0]!.features;
      if (outline?.kind.type !== "sketch") throw new Error("The sample starts with a sketch.");
      outline.kind.sketch.plane = { type: "face", face: { kind: "face", name: "gone", neighbors: [] } };
    });
    expect(shown()).toEqual([]);
  });
});
