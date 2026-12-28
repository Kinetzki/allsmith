import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { choose, start } from "../../test/support/app";
import { shape } from "../../test/support/assembly";
import { drag, percentIn, sliderOf, switchOf, switchView, toldSince } from "../../test/support/exploded";
import { FakeRenderer } from "../../test/support/fakeRenderer";
import { fill, press, submit, turnTo } from "../../test/support/form";
import { settle } from "../../test/support/open";
import { id, IDS } from "../dev/sample";
import type { Project } from "../shared/contract";
import { createWasmRenderer } from "../shared/renderer/wasm";
import { selection } from "../shared/state/selection";
import { openDocument } from "../shared/state/workspace";

const RIGHT = "Split the view to the right";
const ASSEMBLY = { type: "assembly", id: IDS.assembly } as const;
const OTHER = { type: "assembly", id: id(580) } as const;
const [BRACKET, PIN] = [IDS.bracketInstance, IDS.pinInstance];

/** The same parts once more, in an assembly of their own. */
function withOtherAssembly({ assemblies }: Project): void {
  const [first] = assemblies;
  if (first) assemblies.push({ ...structuredClone(first), id: OTHER.id, name: "Other" });
}

const paneAt = (index: number) => within([...document.querySelectorAll<HTMLElement>(".ap-pane")][index]!);

async function openIn(assembly: typeof ASSEMBLY | typeof OTHER) {
  act(() => openDocument(assembly));
  await settle();
  await settle();
}

/** The window with the assembly apart. Every pane gets a renderer that writes down what it is told. */
async function startApart(percent: number, prepare?: (project: Project) => void) {
  const all: FakeRenderer[] = [];
  vi.mocked(createWasmRenderer).mockImplementation(() => {
    const renderer = new FakeRenderer();
    all.push(renderer);
    return Promise.resolve(renderer);
  });
  const fake = await start(prepare ? { prepare } : {});
  await openIn(ASSEMBLY);
  await switchView();
  drag(percent);
  await settle();
  /** Those of the open panes, from left to right. */
  const renderers = () => all.filter(({ isFree }) => !isFree);
  return { fake, renderers };
}

describe("T-VIEW-08 what a pane remembers of the exploded view", () => {
  it("T-VIEW-08 is as far apart as before when the assembly is opened again", async () => {
    const { renderers } = await startApart(40);
    await turnTo("Parts");
    expect(sliderOf()).toBeNull();
    await turnTo("Assemblies");
    await settle();
    expect(percentIn()).toBe("40");
    expect(renderers().map((renderer) => renderer.last("explode"))).toEqual([[0.4]]);
  });

  it("T-VIEW-08 keeps a setting for every assembly", async () => {
    await startApart(40, withOtherAssembly);
    await openIn(OTHER);
    expect(sliderOf()).toBeNull();
    await switchView();
    drag(70);
    await openIn(ASSEMBLY);
    expect(percentIn()).toBe("40");
    await openIn(OTHER);
    expect(percentIn()).toBe("70");
  });

  it("T-VIEW-08 starts a pane that is split off in the same way, and lets it go its own", async () => {
    const { renderers } = await startApart(40);
    await submit(RIGHT);
    await settle();
    expect([percentIn(paneAt(0)), percentIn(paneAt(1))]).toEqual(["40", "40"]);
    expect(renderers().map((renderer) => renderer.last("explode"))).toEqual([[0.4], [0.4]]);
    drag(80, paneAt(1));
    expect([percentIn(paneAt(0)), percentIn(paneAt(1))]).toEqual(["40", "80"]);
  });

  it("T-VIEW-08 is put together after the project was opened again", async () => {
    await startApart(40);
    await choose("Close project");
    await settle();
    fireEvent.click(screen.getByText("Bracket", { selector: ".ap-recent-name" }));
    await settle();
    await settle();
    await openIn(ASSEMBLY);
    expect(sliderOf()).toBeNull();
    await switchView();
    expect(percentIn()).toBe("100");
  });
});

describe("T-VIEW-12 two panes with the same assembly", () => {
  it("T-VIEW-12 switches only the pane that is meant", async () => {
    const { renderers } = await startApart(40);
    await switchView();
    await submit(RIGHT);
    await settle();
    const [, right] = renderers();
    const from = right!.calls.length;
    // As the keyboard does it, without a press of the mouse that makes the pane the active one.
    await switchView(paneAt(0));
    expect([percentIn(paneAt(0)), percentIn(paneAt(1))]).toEqual(["40", undefined]);
    expect(toldSince(right!, from)).toEqual([]);

    await switchView(paneAt(1));
    drag(20, paneAt(0));
    drag(100, paneAt(1));
    expect([percentIn(paneAt(0)), percentIn(paneAt(1))]).toEqual(["20", "100"]);
    expect(renderers().map((renderer) => renderer.last("explode"))).toEqual([[0.2], [1]]);
  });
});

describe("T-VIEW-13 the exploded view while tools are used", () => {
  const picture = () => screen.getByRole("application", { name: "3D view" });

  async function clickOn(renderer: FakeRenderer, body: string, index: number) {
    renderer.under = { body, kind: "face", index };
    fireEvent.pointerDown(picture(), { button: 0, clientX: 100, clientY: 100 });
    fireEvent.pointerUp(picture(), { button: 0, clientX: 100, clientY: 100 });
    await settle();
  }

  it("T-VIEW-13 joins the faces that are clicked where they are shown, and stays apart", async () => {
    const { fake, renderers } = await startApart(40);
    const renderer = renderers()[0]!;
    press("Joint");
    await clickOn(renderer, `${BRACKET}/${IDS.plate}:0`, 1);
    await clickOn(renderer, `${PIN}/${IDS.pinBody}:0`, 0);
    fill("Motion", "Rigid");
    const from = renderer.calls.length;
    await submit("Add");
    await settle();
    expect(fake.applied.at(-1)?.commands).toMatchObject([
      {
        type: "add_joint",
        joint: {
          parent: { instance: BRACKET, at: shape("face", `${IDS.plate}/top`) },
          child: { instance: PIN, at: shape("face", `${IDS.pinBody}/bottom`) },
        },
      },
    ]);
    const told = toldSince(renderer, from).map(([name]) => name);
    expect(told).toContain("setWays");
    expect(told).not.toContain("fit");
    expect(percentIn()).toBe("40");
  });

  it("T-VIEW-13 stays apart while a part is inserted, selected in the list and deleted, and while overlaps are looked for", async () => {
    const { renderers } = await startApart(40);
    const renderer = renderers()[0]!;
    const from = renderer.calls.length;
    press("Interference");
    await settle();
    fireEvent.click(within(screen.getByRole("toolbar", { name: "Assembly" })).getByRole("button", { name: "Insert part" }));
    await submit("Insert");
    await settle();
    expect(percentIn()).toBe("40");
    press("Pin block 1");
    await settle();
    expect(selection.get()).toBeDefined();
    press("Delete Pin block 1");
    await settle();
    await settle();
    expect(percentIn()).toBe("40");
    expect(switchOf().getAttribute("aria-pressed")).toBe("true");
    expect(toldSince(renderer, from).map(([name]) => name)).not.toContain("fit");
  });
});
