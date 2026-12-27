import { describe, expect, it } from "vitest";

import { FakeBackend } from "../../dev/fakeBackend";
import { sampleProject } from "../../dev/sample";
import { completeUpdate } from "../../dev/snapshotUpdate";
import type { Snapshot, SnapshotUpdate } from "../contract";
import { toSnapshot } from "./snapshot";

const snapshot = () => new FakeBackend(sampleProject()).snapshot();
const KINDS = Object.keys(completeUpdate(snapshot()).documents) as (keyof SnapshotUpdate["documents"])[];

/** An answer that names every document but holds none. */
function empty(of = snapshot()): SnapshotUpdate {
  const nothing = Object.fromEntries(KINDS.map((kind) => [kind, []]));
  const { snapshot: whole, documents } = completeUpdate(of);
  return { snapshot: { ...whole, project: { ...whole.project, ...nothing }, parts: {}, assemblies: {} }, documents };
}

describe("a snapshot from the app", () => {
  it("T-SHELL-06 is taken as it is when it holds everything", () => {
    const whole = snapshot();
    expect(toSnapshot(completeUpdate(whole), null)).toEqual(whole);
  });

  it("T-SHELL-06 keeps the documents that did not change, as the same objects", () => {
    const known = snapshot();
    const [first] = known.project.parts;
    const answer = empty(known);
    const renamed = { ...first!, name: "Lid" };
    answer.snapshot = { ...answer.snapshot, revision: 2, project: { ...answer.snapshot.project, parts: [renamed] } };
    const now = toSnapshot(answer, known);
    expect(now.revision).toBe(2);
    expect(now.project.parts.map(({ name }) => name)).toEqual(["Lid", ...known.project.parts.slice(1).map(({ name }) => name)]);
    expect(now.project.parts[1]).toBe(known.project.parts[1]);
    expect(now.project.drawings[0]).toBe(known.project.drawings[0]);
    expect(now.parts[renamed.id]).toBe(known.parts[renamed.id]);
  });

  it.each(KINDS)("T-SHELL-06 keeps the %s that an answer does not repeat", (kind) => {
    const { project, parts, assemblies, ...rest } = snapshot();
    const known = {
      ...rest,
      project: { ...project, [kind]: [{ id: "kept" }] },
      parts: { ...parts, kept: {} },
      assemblies: { ...assemblies, kept: {} },
    } as unknown as Snapshot;
    expect(toSnapshot(empty(known), known).project[kind]).toEqual([{ id: "kept" }]);
  });

  it("T-SHELL-06 drops what is no longer listed and follows the order of the list", () => {
    const known = snapshot();
    const answer = empty(known);
    const [gone, ...left] = answer.documents.parts;
    answer.documents.parts = left.reverse();
    const now = toSnapshot(answer, known);
    expect(now.project.parts.map(({ id }) => id)).toEqual(answer.documents.parts);
    expect(Object.keys(now.parts)).not.toContain(gone);
  });

  it("T-SHELL-06 is refused when it lacks a document that the window does not have either", () => {
    expect(() => toSnapshot(empty(), null)).toThrow("The app left out a document");
  });
});
