import init, { Viewport } from "/wasm/allsmith_renderer_web.js";

export const SIZE = { width: 1600, height: 900 };

/**
 * Opens a viewport and keeps hold of its graphics device, which the module does not expose.
 * `redraw` resolves when the viewport asks for a frame.
 */
export async function openViewport(backend) {
  const graphics = {};
  const redraw = Promise.withResolvers();
  if (backend === "webgl2") {
    Object.defineProperty(navigator, "gpu", { value: undefined });
  } else {
    const requestDevice = GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice = async function (...options) {
      graphics.device = await requestDevice.apply(this, options);
      const { vendor, architecture, description } = this.info;
      graphics.adapter = [vendor, architecture, description].join(" ").trim();
      return graphics.device;
    };
  }
  const getContext = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (kind, ...options) {
    const context = getContext.call(this, kind, ...options);
    if (kind === "webgl2" && context) {
      graphics.gl = context;
      const info = context.getExtension("WEBGL_debug_renderer_info");
      graphics.adapter = context.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : context.RENDERER);
    }
    return context;
  };

  await init();
  const canvas = document.querySelector("canvas");
  const viewport = await Viewport.create(canvas, redraw.resolve);
  viewport.resize(SIZE.width, SIZE.height, 1);
  return { viewport, canvas, graphics, redraw: redraw.promise };
}

export async function fetchScene(name) {
  return new Uint8Array(await (await fetch(`/scene/${name}`)).arrayBuffer());
}

/** Resolves once the GPU has finished everything submitted so far. */
export async function gpuFinished({ device, gl }) {
  if (device) {
    await device.queue.onSubmittedWorkDone();
    return;
  }
  gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
  gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
}

/** Reads the frame that was just drawn. Must run in the same task as `render`. */
export function readCanvas(canvas) {
  const copy = new OffscreenCanvas(canvas.width, canvas.height).getContext("2d");
  copy.drawImage(canvas, 0, 0);
  const { data, width } = copy.getImageData(0, 0, canvas.width, canvas.height);
  return (x, y) => Array.from(data.subarray((y * width + x) * 4, (y * width + x) * 4 + 4));
}

export const nextFrame = () => new Promise(requestAnimationFrame);

export const after = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

/** Takes the graphics device away. Gives what brings it back, which only WebGL2 allows. */
export function loseDevice({ device, gl }) {
  if (device) {
    device.destroy();
    return () => {};
  }
  const loss = gl.getExtension("WEBGL_lose_context");
  loss.loseContext();
  return () => loss.restoreContext();
}

/** Counts the bytes of graphics memory that the module holds. WebGPU only. */
export function countMemory() {
  const sizes = new Map();
  const count = (creator, resource, size) => {
    const create = GPUDevice.prototype[creator];
    GPUDevice.prototype[creator] = function (descriptor) {
      const created = create.call(this, descriptor);
      sizes.set(created, size(descriptor));
      return created;
    };
    const destroy = resource.prototype.destroy;
    resource.prototype.destroy = function () {
      sizes.delete(this);
      destroy.call(this);
    };
  };
  count("createBuffer", GPUBuffer, ({ size }) => size);
  // Every texture of the renderer has four bytes per sample.
  count("createTexture", GPUTexture, ({ size, sampleCount }) => size.width * size.height * sampleCount * 4);
  return () => [...sizes.values()].reduce((sum, size) => sum + size, 0);
}
