import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { joint } from "../../../../test/support/assembly";
import { ON_BOARD, PLACE, TAKE_R1_OFF, withBoardInAssembly } from "../../../../test/support/boardInAssembly";
import { ITEMS } from "../../../../test/support/electronics";
import { drag, percentIn, sliderOf, switchOf, switchView, toldSince } from "../../../../test/support/exploded";
import { holdBack } from "../../../../test/support/form";
import { changeAs, openSample, settle } from "../../../../test/support/open";
import { showPane } from "../../../../test/support/viewportPane";
import { id, IDS } from "../../../dev/sample";
import type { Command, Instance, Project } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";

const ASSEMBLY = { type: "assembly", id: IDS.assembly } as const;
const PART = { type: "part", id: IDS.bracket } as const;
const [BRACKET, PIN, SECOND_PIN] = [IDS.bracketInstance, IDS.pinInstance, id(570)];

const secondPin = (name = "Second pin"): Instance => ({
  id: SECOND_PIN,
  name,
  part: IDS.pin,
  grounded: false,
  placement: { translation: [60, 18, 12], rotation: [0, 0, 0, 1] },
});
const withJoint = (project: Project) => void project.assemblies[0]?.joints.push(joint);

const ADD: Command = { type: "add_instance", assembly: IDS.assembly, instance: secondPin() };
const REMOVE: Command = { type: "delete_instance", assembly: IDS.assembly, instance: SECOND_PIN };
const TURN: Command = {
  type: "edit_joint",
  assembly: IDS.assembly,
  joint: { ...joint, motion: { type: "revolute", angle: 75 } },
};
const LENGTHEN: Command = {
  type: "edit_feature",
  part: IDS.pin,
  feature: IDS.pinBody,
  kind: { type: "extrude", sketch: IDS.pinOutline, distance: 45, direction: "normal", operation: { type: "new_body" } },
};

async function open(prepare?: (project: Project) => void) {
  const fake = await openSample(prepare);
  const { renderer, pane } = await showPane(ASSEMBLY);
  return { fake, renderer, pane, asked: () => fake.count("scene_changes") };
}

async function openApart(percent: number, prepare?: (project: Project) => void) {
  const opened = await open(prepare);
  await switchView();
  drag(percent);
  await settle();
  return opened;
}

/** What the stand-in says: one above the other, 30 mm apart. */
const waysOf = (...instances: string[]) => [
  "setWays",
  instances.map((instance) => `${instance}/`),
  new Float32Array(instances.flatMap((_, index) => [0, 0, index * 30])),
];

describe("T-VIEW-05 the switch of the exploded view", () => {
  it("T-VIEW-05 shows the assembly fully apart and framed", async () => {
    const { fake, renderer, asked } = await open();
    const [before, from] = [asked(), renderer.calls.length];
    await switchView();
    expect(asked()).toBe(before + 1);
    expect(fake.calls.at(-1)).toMatchObject({ command: "scene_changes", args: { exploded: true } });
    expect(toldSince(renderer, from)).toEqual([waysOf(BRACKET, PIN), ["explode", 1], ["fit"], ["explode", 1]]);
    expect(renderer.names().at(-1)).toBe("render");
    expect(switchOf().getAttribute("aria-pressed")).toBe("true");
    expect(percentIn()).toBe("100");
  });

  it("T-VIEW-05 frames it as large as it is fully apart, also when it is shown less far apart", async () => {
    const { renderer } = await openApart(40);
    await switchView();
    const from = renderer.calls.length;
    await switchView();
    expect(toldSince(renderer, from)).toEqual([waysOf(BRACKET, PIN), ["explode", 1], ["fit"], ["explode", 0.4]]);
  });

  it("T-VIEW-05 puts it together again without asking", async () => {
    const { renderer, asked } = await open();
    await switchView();
    const [before, from] = [asked(), renderer.calls.length];
    await switchView();
    expect(asked()).toBe(before);
    expect(toldSince(renderer, from)).toEqual([["explode", 0], ["fit"]]);
    expect(sliderOf()).toBeNull();
  });

  it("T-VIEW-05 counts as well when it is pressed before the first picture is there", async () => {
    const fake = await openSample();
    const answerNext = holdBack(fake, "scene_changes", (args) => fake.usual("scene_changes", args));
    const { renderer } = await showPane(ASSEMBLY);
    await switchView();
    await answerNext();
    const from = renderer.calls.length;
    await answerNext();
    expect(toldSince(renderer, from)).toEqual([waysOf(BRACKET, PIN), ["explode", 1], ["fit"], ["explode", 1]]);
    drag(40);
    expect(renderer.last("explode")).toEqual([0.4]);
  });
});

describe("T-VIEW-06 the slider of the exploded view", () => {
  it("T-VIEW-06 moves the parts at every step, and neither asks nor moves the camera", async () => {
    const { renderer, asked } = await open();
    await switchView();
    const [before, from] = [asked(), renderer.calls.length];
    for (const percent of [80, 40, 41, 0]) {
      drag(percent);
      expect(screen.getByText(`${percent} %`)).toBeDefined();
    }
    await settle();
    expect(toldSince(renderer, from)).toEqual([0.8, 0.4, 0.41, 0].map((share) => ["explode", share]));
    expect(renderer.names().at(-1)).toBe("render");
    expect(asked()).toBe(before);
  });

  it("T-VIEW-06 is still there at 0 %", async () => {
    await openApart(0);
    expect(percentIn()).toBe("0");
    expect(switchOf().getAttribute("aria-pressed")).toBe("true");
  });

  it("T-VIEW-06 frames what is shown when the user asks for it", async () => {
    const { renderer } = await openApart(40);
    const from = renderer.calls.length;
    fireEvent.click(screen.getByRole("button", { name: "Fit the model in the window" }));
    expect(toldSince(renderer, from)).toEqual([["fit"]]);
  });
});

describe("T-VIEW-07 the exploded view follows changes", () => {
  it.each<[string, (project: Project) => void, Command, string[], ReturnType<typeof waysOf>]>([
    ["a joint's value", withJoint, TURN, [], waysOf(BRACKET, PIN)],
    ["a longer part", () => undefined, LENGTHEN, ["updateBodies"], waysOf(BRACKET, PIN)],
    ["a new part", () => undefined, ADD, ["updateBodies"], waysOf(BRACKET, PIN, SECOND_PIN)],
  ])("T-VIEW-07 shows %s together with the new ways, and leaves camera and slider alone", async (_, prepare, command, bodies, ways) => {
    const { fake, renderer } = await openApart(40, prepare);
    const from = renderer.calls.length;
    await changeAs(fake, "agent", [command]);
    const told = toldSince(renderer, from);
    expect(told.map(([name]) => name)).toEqual([...bodies, "setWays"]);
    expect(told.at(-1)).toEqual(ways);
    const names = renderer.names().slice(from);
    const bodiesThenWays = names.slice(names.indexOf(bodies[0] ?? "setWays"), names.indexOf("setWays") + 1);
    expect(bodiesThenWays).toEqual([...bodies, "setWays"]);
    expect(percentIn()).toBe("40");
  });

  it("T-VIEW-07 follows a deleted part, and the undo that brings it back", async () => {
    const { fake, renderer } = await openApart(40, (project) => project.assemblies[0]?.instances.push(secondPin()));
    const from = renderer.calls.length;
    await changeAs(fake, "user", [REMOVE]);
    expect(toldSince(renderer, from)).toEqual([["removeBody", `${SECOND_PIN}/${IDS.pinBody}:0`], waysOf(BRACKET, PIN)]);
    const next = renderer.calls.length;
    await act(() => backend.change.undo());
    await settle();
    await settle();
    expect(toldSince(renderer, next).map(([name]) => name)).toEqual(["updateBodies", "setWays"]);
    expect(renderer.last("setWays")).toEqual(waysOf(BRACKET, PIN, SECOND_PIN).slice(1));
    expect(percentIn()).toBe("40");
  });

  it("T-VIEW-07 ends with the ways of the last change when answers are late", async () => {
    const { fake, renderer } = await openApart(40);
    const answer = holdBack(fake, "scene_changes", (args) => fake.usual("scene_changes", args));
    const from = renderer.calls.length;
    await changeAs(fake, "agent", [ADD]);
    await changeAs(fake, "agent", [REMOVE]);
    await answer();
    await answer();
    await settle();
    const told = toldSince(renderer, from).filter(([name]) => name === "setWays");
    expect(told.at(-1)).toEqual(waysOf(BRACKET, PIN));
  });

  it("T-VIEW-07 asks nothing when something else has changed", async () => {
    const { fake, renderer, asked } = await openApart(40);
    const [before, from] = [asked(), renderer.calls.length];
    await changeAs(fake, "user", [{ type: "rename_drawing", drawing: IDS.drawing, name: "Other" }]);
    expect(asked()).toBe(before);
    expect(toldSince(renderer, from)).toEqual([]);
  });
});

describe("T-VIEW-09 the name beside the pointer", () => {
  const named = () => document.querySelector(".vp-pointed");
  const PIN_BODY = `${PIN}/${IDS.pinBody}:0`;

  async function point(percent: number, prepare?: (project: Project) => void) {
    const opened = await openApart(percent, prepare);
    const at = (body: string | undefined, x = 100, y = 100) => {
      opened.renderer.under = body === undefined ? undefined : { body, kind: "face", index: 1 };
      fireEvent.pointerMove(opened.pane, { clientX: x, clientY: y });
    };
    return { ...opened, at };
  }

  it("T-VIEW-09 is the one from the list, and goes with the part", async () => {
    const { at } = await point(40);
    at(PIN_BODY);
    expect(named()?.textContent).toBe("Pin block 1");
    at(`${BRACKET}/${IDS.plate}:0`);
    expect(named()?.textContent).toBe("Bracket plate 1");
    at(undefined);
    expect(named()).toBeNull();
  });

  it("T-VIEW-09 is that of the part when the instance has none of its own", async () => {
    const { at } = await point(40, (project) => project.assemblies[0]?.instances.push(secondPin("")));
    at(`${SECOND_PIN}/${IDS.pinBody}:0`);
    expect(named()?.textContent).toBe("Pin block");
  });

  it("T-VIEW-09 says on which board a component is", async () => {
    const { fake, at } = await point(100, withBoardInAssembly);
    at(`${PLACE}/${ON_BOARD.r1}:0`);
    expect(named()?.textContent).toBe("R1 on Blinker board");
    at(`${PLACE}/${ON_BOARD.h1}:0`);
    expect(named()?.textContent).toMatch(/ on Blinker board$/);
    at(`${PLACE}/${ITEMS.board}:0`);
    expect(named()?.textContent).toBe("Blinker board");
    await changeAs(fake, "agent", [TAKE_R1_OFF]);
    at(`${PLACE}/${ON_BOARD.r1}:0`);
    expect(named()).toBeNull();
  });

  it.each([
    [10, 20, "left: 24px; top: 34px;"],
    [790, 20, "right: 18px; top: 34px;"],
    [10, 580, "left: 24px; bottom: 28px;"],
    [790, 580, "right: 18px; bottom: 28px;"],
  ])("T-VIEW-09 stands on the side of the pointer where there is room, at %d, %d", async (x, y, style) => {
    let report = () => {};
    class Observer {
      observe() {}
      disconnect() {}
      constructor(callback: () => void) {
        report = callback;
      }
    }
    vi.stubGlobal("ResizeObserver", Observer);
    vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
    vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
    const { at } = await point(40);
    act(() => report());
    at(PIN_BODY, x, y);
    expect(named()?.getAttribute("style")).toBe(style);
  });

  it("T-VIEW-09 shows a hostile name as text", async () => {
    const name = "<img src=x onerror=alert(1)>";
    const { at } = await point(40, (project) => project.assemblies[0]?.instances.push(secondPin(name)));
    at(`${SECOND_PIN}/${IDS.pinBody}:0`);
    expect(named()?.textContent).toBe(name);
    expect(named()?.children).toHaveLength(0);
  });

  it("T-VIEW-09 is not there while the camera moves, after the pointer has left, and when the assembly is put together", async () => {
    const { pane, at } = await point(40);
    at(PIN_BODY);
    fireEvent.pointerDown(pane, { button: 0, clientX: 100, clientY: 100 });
    fireEvent.pointerMove(pane, { clientX: 130, clientY: 110 });
    expect(named()).toBeNull();
    fireEvent.pointerUp(pane, { button: 0, clientX: 130, clientY: 110 });
    at(PIN_BODY);
    expect(named()).not.toBeNull();
    fireEvent.wheel(pane, { deltaY: -100, clientX: 100, clientY: 100 });
    expect(named()).toBeNull();
    at(PIN_BODY);
    fireEvent.pointerLeave(pane);
    expect(named()).toBeNull();
    at(PIN_BODY);
    fireEvent.pointerEnter(sliderOf()!.closest(".vp-exploded")!);
    expect(named()).toBeNull();
    at(PIN_BODY);
    // With the keyboard, so that the pointer stays where it is.
    await switchView();
    expect(named()).toBeNull();
    at(PIN_BODY);
    expect(named()).toBeNull();
  });
});

describe("T-VIEW-10 a document with nothing to pull apart", () => {
  const REASON = "Exploded view: Needs two parts that can be seen";
  const onlyBracket = (project: Project) => void project.assemblies[0]?.instances.splice(1);
  const REMOVE_PIN: Command = { type: "delete_instance", assembly: IDS.assembly, instance: PIN };

  it("T-VIEW-10 has a grey switch that says why, until there is a second part", async () => {
    const { fake } = await open(onlyBracket);
    expect([switchOf().disabled, switchOf().title]).toEqual([true, REASON]);
    await changeAs(fake, "agent", [ADD]);
    expect([switchOf().disabled, switchOf().title]).toEqual([false, ""]);
    await switchView();
    expect(percentIn()).toBe("100");
  });

  it.each<[string, Command]>([
    ["a part without a body", { type: "delete_feature", part: IDS.pin, feature: IDS.pinBody }],
    ["a part that was deleted from the project", { type: "delete_part", part: IDS.pin }],
  ])("T-VIEW-10 does not count %s", async (_, command) => {
    const { fake } = await open();
    expect(switchOf().disabled).toBe(false);
    await changeAs(fake, "agent", [command]);
    expect(switchOf().title).toBe(REASON);
  });

  it("T-VIEW-10 puts the assembly together when the second part goes, and apart again when it comes back", async () => {
    const { fake, renderer } = await openApart(40);
    const from = renderer.calls.length;
    await changeAs(fake, "user", [REMOVE_PIN]);
    expect([switchOf().disabled, sliderOf()]).toEqual([true, null]);
    expect(renderer.last("explode")).toEqual([0]);
    expect(renderer.names().slice(from)).toContain("fit");
    await act(() => backend.change.undo());
    await settle();
    await settle();
    expect([switchOf().disabled, percentIn()]).toEqual([false, "40"]);
    expect(renderer.last("explode")).toEqual([0.4]);
  });

  it("T-VIEW-10 has no switch when it is a part", async () => {
    await openSample();
    await showPane(PART);
    expect(screen.queryByRole("button", { name: /^Exploded view/ })).toBeNull();
  });
});

describe("T-VIEW-11 an answer that takes long or fails", () => {
  const isWaiting = () => screen.queryByText("Working out the order…") !== null;
  const message = () => screen.queryByRole("alert")?.textContent;

  async function press() {
    const opened = await open();
    const answer = holdBack(opened.fake, "scene_changes", (args) => opened.fake.usual("scene_changes", args));
    const from = opened.renderer.calls.length;
    await switchView();
    return { ...opened, answer, from };
  }

  it("T-VIEW-11 says that it works on it, and nothing moves until then", async () => {
    const { renderer, answer, from } = await press();
    expect(isWaiting()).toBe(true);
    drag(40);
    expect(toldSince(renderer, from)).toEqual([]);
    await answer();
    expect(isWaiting()).toBe(false);
    expect(renderer.last("explode")).toEqual([0.4]);
  });

  it("T-VIEW-11 does not use an answer that comes after the view was switched off", async () => {
    const { renderer, answer, asked } = await press();
    const before = asked();
    await switchView();
    await answer();
    expect(asked()).toBe(before);
    expect(renderer.count("explode")).toBe(1);
    expect(renderer.last("explode")).toEqual([0]);
    expect([isWaiting(), sliderOf()]).toEqual([false, null]);
  });

  it("T-VIEW-11 comes apart as soon as the first answer is there when something changes meanwhile", async () => {
    const { fake, renderer, answer } = await press();
    await changeAs(fake, "agent", [ADD]);
    await answer();
    expect(isWaiting()).toBe(false);
    await answer();
    expect(renderer.last("setWays")).toEqual(waysOf(BRACKET, PIN, SECOND_PIN).slice(1));
  });

  it("T-VIEW-11 keeps the last picture after a failure and says why, until the view is switched off", async () => {
    const { fake, renderer } = await open();
    const from = renderer.calls.length;
    fake.refuse("scene_changes", { code: "KERNEL_CRASH", message: "the geometry kernel stopped" });
    await switchView();
    expect(message()).toContain("The model could not be refreshed. The geometry kernel stopped.");
    expect(isWaiting()).toBe(false);
    expect(toldSince(renderer, from)).toEqual([]);
    fake.off("scene_changes");
    await switchView();
    expect(message()).toBeUndefined();
    await switchView();
    expect(renderer.last("explode")).toEqual([1]);
  });

  it("T-VIEW-11 stays apart when a change cannot be followed, and asks once more when it is put together", async () => {
    const { fake, renderer, asked } = await openApart(40);
    const from = renderer.calls.length;
    fake.refuse("scene_changes", { code: "KERNEL_CRASH", message: "the geometry kernel stopped" });
    await changeAs(fake, "agent", [ADD]);
    expect(message()).toContain("The geometry kernel stopped.");
    expect([toldSince(renderer, from), percentIn()]).toEqual([[], "40"]);
    fake.off("scene_changes");
    await switchView();
    expect(message()).toBeUndefined();
    expect(toldSince(renderer, from).map(([name]) => name)).toEqual(["explode", "fit", "updateBodies"]);

    await switchView();
    const before = asked();
    await switchView();
    expect(asked()).toBe(before);
  });

  it("T-VIEW-11 asks again when the switch is pressed after the first picture has failed", async () => {
    const fake = await openSample();
    fake.refuse("scene_changes", { code: "KERNEL_CRASH", message: "the geometry kernel stopped" });
    const { renderer } = await showPane(ASSEMBLY);
    expect(message()).toContain("The geometry kernel stopped.");
    fake.off("scene_changes");
    await switchView();
    expect(message()).toBeUndefined();
    expect(renderer.last("explode")).toEqual([1]);
  });
});
