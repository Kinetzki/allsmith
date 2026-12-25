import { describe, expect, it, vi } from "vitest";

import { loadOnce } from "./loadOnce";

describe("loadOnce", () => {
  it("gives everyone the same, however many ask before it is there", async () => {
    const load = vi.fn(() => Promise.resolve({}));
    const get = loadOnce(load);
    const [first, second] = await Promise.all([get(), get()]);
    expect(second).toBe(first);
    expect(await get()).toBe(first);
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("tries again after a failure", async () => {
    const load = vi.fn().mockRejectedValueOnce(new Error("no answer")).mockResolvedValueOnce("module");
    const get = loadOnce(load);
    await expect(get()).rejects.toThrow("no answer");
    await expect(get()).resolves.toBe("module");
  });
});
