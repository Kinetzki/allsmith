import type { CreateRenderer, RendererModule } from "./types";

// A glob, because the module is a build product: without it the app still compiles and says so.
const modules = import.meta.glob<RendererModule>("../../../generated/wasm/*.js");

let loading: Promise<RendererModule> | undefined;

async function load(): Promise<RendererModule> {
  const [importModule] = Object.values(modules);
  if (!importModule) throw new Error("This build does not contain the 3D renderer.");
  const module = await importModule();
  await module.default();
  return module;
}

/** The renderer tries WebGPU and then WebGL2 itself, and fails when neither works. */
export const createWasmRenderer: CreateRenderer = async (canvas, redraw) => {
  loading ??= load();
  try {
    return await (await loading).Viewport.create(canvas, redraw);
  } catch (cause) {
    loading = undefined;
    throw cause;
  }
};
