import { loadOnce } from "./loadOnce";
import type { CreateFlatRenderer, CreateRenderer, RendererModule } from "./types";

// A glob, because the module is a build product: without it the app still compiles and says so.
const modules = import.meta.glob<RendererModule>("../../generated/wasm/*.js");

const loadModule = loadOnce(async () => {
  const [importModule] = Object.values(modules);
  if (!importModule) throw new Error("This build does not contain the renderer.");
  const module = await importModule();
  await module.default();
  return module;
});

/** Both kinds of renderer try WebGPU and then WebGL2 themselves, and fail when neither works. */
export const createWasmRenderer: CreateRenderer = async (canvas, redraw) =>
  (await loadModule()).Viewport.create(canvas, redraw);

export const createWasmFlatRenderer: CreateFlatRenderer = async (canvas, redraw) =>
  (await loadModule()).FlatViewport.create(canvas, redraw);
