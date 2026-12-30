import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { switchView, toldSince } from "../../../../test/support/exploded";
import { FakeRenderer } from "../../../../test/support/fakeRenderer";
import { press } from "../../../../test/support/form";
import { changeAs, openSample, settle } from "../../../../test/support/open";
import { showPane } from "../../../../test/support/viewportPane";
import { IDS } from "../../../dev/sample";
import type { Command } from "../../../shared/contract";

const ASSEMBLY = { type: "assembly", id: IDS.assembly } as const;
const LENGTHEN: Command = {
  type: "edit_feature",
  part: IDS.pin,
  feature: IDS.pinBody,
  kind: { type: "extrude", sketch: IDS.pinOutline, distance: 45, direction: "normal", operation: { type: "new_body" } },
};

const button = () => screen.getByRole<HTMLButtonElement>("button", { name: "Section" });
const slider = () => screen.queryByRole<HTMLInputElement>("slider", { name: "Cut at" });
const isPressed = (name: string) => screen.getByRole("button", { name }).getAttribute("aria-pressed");

function moveTo(place: string): void {
  fireEvent.change(slider()!, { target: { value: place } });
}

/** The model reaches from (0, 0, 0) to (60, 40, 20). */
async function open(renderer = new FakeRenderer()) {
  const fake = await openSample();
  const { pane } = await showPane(ASSEMBLY, renderer);
  return { fake, renderer, pane, plane: () => renderer.last("setSection")?.[0] };
}

const planeOf = (...numbers: number[]) => new Float32Array(numbers);

describe("T-VIEW-42 looking inside", () => {
  it("T-VIEW-42 cuts the model in the middle, and leaves the camera alone", async () => {
    const { renderer, plane } = await open();
    expect([renderer.count("setSection"), slider()]).toEqual([0, null]);
    const from = renderer.calls.length;
    press("Section");
    expect(toldSince(renderer, from)).toEqual([["setSection", planeOf(1, 0, 0, 30)]]);
    expect(isPressed("Section")).toBe("true");
    const { min, max, step, value } = slider()!;
    expect([min, max, step, value]).toEqual(["0", "60", "0.1", "30"]);
    expect(screen.getByText("30 mm")).toBeDefined();
    await settle();
    expect(renderer.names().at(-1)).toBe("render");
    press("Section");
    expect([plane(), slider()]).toEqual([undefined, null]);
  });

  it("T-VIEW-42 cuts across each axis, where it was cut there last, and shows either side", async () => {
    const { plane } = await open();
    press("Section");
    moveTo("12.5");
    expect(plane()).toEqual(planeOf(1, 0, 0, 12.5));
    press("Y");
    expect([plane(), isPressed("X"), isPressed("Y")]).toEqual([planeOf(0, -1, 0, -20), "false", "true"]);
    press("Z");
    expect(plane()).toEqual(planeOf(0, 0, 1, 10));
    press("Show the other side");
    expect(plane()).toEqual(planeOf(0, 0, -1, -10));
    press("X");
    expect(plane()).toEqual(planeOf(-1, 0, 0, -12.5));
    press("Section");
    press("Section");
    expect(plane()).toEqual(planeOf(-1, 0, 0, -12.5));
  });

  it("T-VIEW-42 stays where it is when the model changes, although that reaches further then", async () => {
    const { fake, renderer, plane } = await open();
    press("Section");
    const from = renderer.calls.length;
    renderer.reach = planeAsReach(0, 0, 0, 90.04, 40, 45);
    await changeAs(fake, "agent", [LENGTHEN]);
    expect(renderer.names().slice(from)).toContain("updateBodies");
    expect(renderer.names().slice(from)).not.toContain("setSection");
    expect(plane()).toEqual(planeOf(1, 0, 0, 30));
    expect([slider()!.max, slider()!.value]).toEqual(["90.1", "30"]);
  });

  it("T-VIEW-42 reaches as far as the parts do while they are apart", async () => {
    const { renderer } = await open();
    press("Section");
    renderer.reach = planeAsReach(-10, 0, 0, 60, 40, 200);
    await switchView();
    expect([slider()!.min, slider()!.value]).toEqual(["-10", "30"]);
    expect(screen.getByRole("slider", { name: "Exploded" })).toBeDefined();
  });

  it("T-VIEW-42 is not offered while there is nothing to cut, and says what it cannot do", async () => {
    const renderer = new FakeRenderer();
    renderer.reach = undefined;
    const { pane } = await open(renderer);
    expect(button().disabled).toBe(true);
    renderer.reach = planeAsReach(0, 0, 0, 0.05, 1, 1);
    // Whatever moves the camera next asks for it again.
    await switchView();
    expect([button().disabled, pane.isConnected]).toEqual([false, true]);
    expect(button().title).toContain("Where bodies lie in one another, the cut can have the colour of either.");
    press("Section");
    expect([slider()!.step, slider()!.max]).toEqual(["0.001", "0.05"]);
  });

  it("T-VIEW-42 keeps the pointer's moves over the bar from the model", async () => {
    const { renderer, pane } = await open();
    press("Section");
    renderer.under = { body: `${IDS.pinInstance}/${IDS.pinBody}:0`, kind: "face", index: 0 };
    fireEvent.pointerMove(pane, { clientX: 100, clientY: 100 });
    expect(renderer.last("setHighlight")?.[0]).toMatchObject({ kind: "face" });
    act(() => void fireEvent.pointerEnter(slider()!.closest(".vp-bar")!));
    fireEvent.pointerMove(slider()!, { clientX: 100, clientY: 500 });
    await settle();
    expect(renderer.last("setHighlight")?.[0]).toBeUndefined();
  });
});

const planeAsReach = (...corners: number[]) => new Float64Array(corners);
