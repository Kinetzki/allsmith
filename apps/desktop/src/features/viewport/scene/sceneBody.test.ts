import { describe, expect, it } from "vitest";

import { ON_BOARD, PLACE, withBoardInAssembly } from "../../../../test/support/boardInAssembly";
import { ITEMS } from "../../../../test/support/electronics";
import { FakeBackend } from "../../../dev/fakeBackend";
import { IDS, sampleProject } from "../../../dev/sample";
import type { DocumentRef } from "../../../shared/state/workspace";
import { isOnBoard, resolveSceneBody, shownMembers, startOfBodies } from "./sceneBody";

const PART: DocumentRef = { type: "part", id: IDS.bracket };
const ASSEMBLY: DocumentRef = { type: "assembly", id: IDS.assembly };

const project = sampleProject();
withBoardInAssembly(project);

describe("the names of bodies in the picture", () => {
  it.each([
    [
      "a part on its own",
      `${IDS.plate}:0`,
      PART,
      { member: { part: IDS.bracket }, instance: null, body: { feature: IDS.plate, index: 0 } },
    ],
    [
      "a part in an assembly",
      `${IDS.pinInstance}/${IDS.pinBody}:2`,
      ASSEMBLY,
      { member: { part: IDS.pin }, instance: IDS.pinInstance, body: { feature: IDS.pinBody, index: 2 } },
    ],
    [
      "the plate of a board",
      `${PLACE}/${ITEMS.board}:0`,
      ASSEMBLY,
      { member: { board: ITEMS.board }, instance: PLACE, body: { feature: ITEMS.board, index: 0 } },
    ],
    ["a component", `${PLACE}/${ON_BOARD.r1}:3`, ASSEMBLY, { instance: PLACE, item: ON_BOARD.r1 }],
    ["a loose footprint", `${PLACE}/${ON_BOARD.h1}:0`, ASSEMBLY, { instance: PLACE, item: ON_BOARD.h1 }],
  ] as const)("lead to %s", (_, name, document, owner) => {
    expect(resolveSceneBody(name, project, document)).toEqual(owner);
  });

  it.each([
    ["an instance that is gone", `${IDS.joint}/${IDS.pinBody}:0`, ASSEMBLY],
    ["a component in a part", `${ON_BOARD.r1}:0`, PART],
    ["no index", `${PLACE}/${ITEMS.board}`, ASSEMBLY],
    ["an unknown kind", `${PLACE}/track:${ITEMS.track}:0`, ASSEMBLY],
    ["nothing", "", ASSEMBLY],
  ] as const)("lead nowhere with %s", (_, name, document) => {
    expect(resolveSceneBody(name, project, document)).toBeUndefined();
  });

  it("tell what lies on a board from everything with faces to join at", () => {
    const names = [`${ON_BOARD.r1}:0`, `${ON_BOARD.h1}:0`, `${ITEMS.board}:0`, `${IDS.pinBody}:0`];
    expect(names.map((name) => isOnBoard(`${PLACE}/${name}`))).toEqual([true, true, false, false]);
  });

  it("of a component start with it alone", () => {
    const start = startOfBodies({ instance: PLACE, item: ON_BOARD.r1 });
    expect(`${PLACE}/${ON_BOARD.r1}:12`.startsWith(start)).toBe(true);
    expect(`${PLACE}/${ON_BOARD.r1}2:0`.startsWith(start)).toBe(false);
  });
});

describe("the members that have something to pick", () => {
  const membersOf = (change: (fake: FakeBackend) => void, document: DocumentRef = ASSEMBLY) => {
    const fake = new FakeBackend(structuredClone(project));
    change(fake);
    return shownMembers(fake.snapshot(), document);
  };
  const PARTS = [{ part: IDS.bracket }, { part: IDS.pin }];

  it("are each named once", () => {
    const twice = (fake: FakeBackend) => {
      const [assembly] = fake.project.assemblies;
      const [first] = assembly?.instances ?? [];
      if (first) assembly?.instances.push({ ...first, id: "another" });
    };
    expect(membersOf(twice)).toEqual([...PARTS, { board: ITEMS.board }]);
    expect(membersOf(() => undefined, PART)).toEqual([{ part: IDS.bracket }]);
  });

  it.each<[string, (fake: FakeBackend) => void]>([
    ["was deleted", ({ project }) => (project.boards = [])],
    ["has no edge", ({ project }) => Object.assign(project.boards[0] ?? {}, { outline: { type: "none" } })],
  ])("leave out a board that %s, because the app has no faces of it", (_, change) => {
    expect(membersOf(change)).toEqual(PARTS);
  });
});
