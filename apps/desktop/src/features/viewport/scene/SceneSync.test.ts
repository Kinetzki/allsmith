import { beforeEach, describe, expect, it, vi } from "vitest";

import type { ModelRef, SceneWay } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { SceneSync } from "./SceneSync";

const MODEL: ModelRef = { type: "assembly", id: "case" };
const OTHER: ModelRef = { type: "part", id: "lid" };

type Hashes = Record<string, string>;

/** Of everything whose name begins like that. */
const WAY: SceneWay = { beginning: "a", way: [0, 0, 5] };

/** Answers with these bodies, whose bytes are the ids of those that the window did not know. */
function answer(...scenes: Hashes[]) {
  const asked: Hashes[] = [];
  let latest: Hashes = {};
  vi.spyOn(backend.query, "sceneChanges").mockImplementation((_, known, exploded) => {
    asked.push(known);
    latest = scenes.shift() ?? latest;
    const bodies = Object.entries(latest).map(([id, hash]) => ({ id, hash }));
    const sent = bodies.filter(({ id, hash }) => known[id] !== hash).map(({ id }) => id);
    const header = { revision: 1, bodies, ways: exploded ? [WAY] : [], without_body: null };
    return Promise.resolve({ header, bodies: new TextEncoder().encode(sent.join()) });
  });
  return asked;
}

const steps: string[] = [];
const told = (name: string) => (bytes: Uint8Array) => void steps.push(`${name} ${new TextDecoder().decode(bytes)}`);

const target = {
  setScene: told("set"),
  updateBodies: told("update"),
  removeBody: (id: string) => void steps.push(`remove ${id}`),
  setWays: (beginnings: string[], ways: Float32Array) => void steps.push(`ways ${beginnings} ${ways}`),
};

beforeEach(() => void steps.splice(0));

describe("SceneSync", () => {
  it("takes new bodies in before it removes those that are gone, because they can share a shape", async () => {
    answer({ a: "1", b: "1" }, { b: "1", c: "1" });
    const sync = new SceneSync(target);
    await sync.sync(MODEL);
    await sync.sync(MODEL);
    expect(steps).toEqual(["set a,b", "update c", "remove a"]);
  });

  it("asks once more with nothing known when the renderer misses a shape", async () => {
    const asked = answer({ a: "1", b: "1" }, { a: "2" }, { a: "2" }, { a: "3" });
    const updateBodies = vi.fn(target.updateBodies).mockImplementationOnce(() => {
      throw new Error("the scene uses a shape that is not here");
    });
    const sync = new SceneSync({ ...target, updateBodies });
    await sync.sync(MODEL);
    const { isNewModel } = await sync.sync(MODEL, true);
    expect(asked).toEqual([{}, { a: "1", b: "1" }, {}]);
    expect(steps).toEqual(["set a,b", "set a", "ways a 0,0,5"]);
    // Otherwise the camera would jump.
    expect(isNewModel).toBe(false);
    await sync.sync(MODEL);
    expect(asked.at(-1)).toEqual({ a: "2" });
    expect(steps.at(-1)).toBe("update a");
  });

  it("does not ask a third time when the complete scene is refused as well", async () => {
    const asked = answer({ a: "1" }, { a: "2" }, { a: "2" }, { a: "2" });
    const damaged = () => {
      throw new Error("damaged");
    };
    const setScene = vi.fn(target.setScene);
    const sync = new SceneSync({ ...target, setScene, updateBodies: damaged });
    await sync.sync(MODEL);
    setScene.mockImplementationOnce(damaged);
    await expect(sync.sync(MODEL)).rejects.toThrow("damaged");
    expect(asked).toHaveLength(3);
    // The last good picture is still there, so the next answer is compared with it.
    await sync.sync(MODEL);
    expect(asked[3]).toEqual({ a: "1" });
  });

  it("gives the renderer nothing to take in when bodies only went", async () => {
    answer({ a: "1", b: "1" }, { a: "1" });
    const sync = new SceneSync(target);
    await sync.sync(MODEL);
    await sync.sync(MODEL);
    expect(steps).toEqual(["set a,b", "remove b"]);
  });

  it("says where the parts go right after the bodies, and only when that is asked for", async () => {
    answer({ a: "1" }, { a: "2", b: "1" }, { a: "2" });
    const sync = new SceneSync(target);
    for (const isExploded of [false, true, false]) await sync.sync(MODEL, isExploded);
    expect(steps).toEqual(["set a", "update a,b", "ways a 0,0,5", "remove b"]);
  });

  it("begins anew with another model", async () => {
    const asked = answer({ a: "1" }, { b: "1" });
    const sync = new SceneSync(target);
    await sync.sync(MODEL);
    expect(await sync.sync(OTHER)).toMatchObject({ isNewModel: true, bodyCount: 1 });
    expect(asked[1]).toEqual({});
    expect(steps.at(-1)).toBe("set b");
  });

  it("knows the bodies of the picture by how their names start", async () => {
    answer({ "x/component:1:0": "1", "x/component:1:1": "1", "x/component:12:0": "1" });
    const sync = new SceneSync(target);
    await sync.sync(MODEL);
    expect(sync.bodiesOf("x/component:1:")).toEqual(["x/component:1:0", "x/component:1:1"]);
  });
});
