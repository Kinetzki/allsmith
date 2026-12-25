import { defineConfig } from "vitest/config";

/** Apart from the other tests, because these need the finished app. */
export default defineConfig({
  test: { include: ["test/window/*.test.ts"], testTimeout: 180_000, hookTimeout: 180_000, fileParallelism: false },
});
