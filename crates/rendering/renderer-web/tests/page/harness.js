import init from "/wasm/allsmith_renderer_web.js";

export const SIZE = { width: 1600, height: 900 };

/**
 * Opens a view of the given class and keeps hold of its graphics device, which the module does not expose.
 * `redraw` resolves when the view asks for a frame.
 */
export async function openViewport(View, backend) {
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
  const viewport = await View.create(canvas, redraw.resolve);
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

/** Draws a frame and gives the colour of each place in it. */
export function look({ viewport, canvas }, places) {
  viewport.render();
  const pixel = readCanvas(canvas);
  return Object.fromEntries(Object.entries(places).map(([name, place]) => [name, pixel(...place)]));
}

/** The message of the error that something throws, or nothing. */
export function refusal(action) {
  try {
    action();
    return "";
  } catch (error) {
    return error.message;
  }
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

/** Counts the bytes that the module sends to the graphics device. WebGPU only. */
export function countUploads() {
  let sum = 0;
  const writeBuffer = GPUQueue.prototype.writeBuffer;
  GPUQueue.prototype.writeBuffer = function (buffer, offset, data, start = 0, size = data.byteLength - start) {
    sum += size;
    writeBuffer.call(this, buffer, offset, data, start, size);
  };
  return () => sum;
}

/**
 * Takes the graphics device away and draws again when the view asks for it. The picture must already be there; gives
 * the colour of one pixel before and after.
 */
export async function recovery({ viewport, canvas, graphics, redraw }, pixel) {
  viewport.render();
  const before = readCanvas(canvas)(...pixel);
  const restore = loseDevice(graphics);
  // The view has not heard of the loss yet, so this frame meets a device that is already gone.
  viewport.render();
  await after(100);
  viewport.render();
  restore();
  const isAsked = await Promise.race([redraw.then(() => true), after(10_000)]);
  viewport.render();
  return { isAsked, before, after: readCanvas(canvas)(...pixel) };
}

/** Takes the graphics device away and gives no other one. */
export async function deviceLostForGood(opened) {
  GPU.prototype.requestAdapter = async () => null;
  loseDevice(opened.graphics);
  return announcement(opened);
}

/** Whether the view asks for a frame, and what this and the next one say. */
export async function announcement({ viewport, redraw }) {
  const isAsked = await Promise.race([redraw.then(() => true), after(10_000)]);
  const errors = [0, 1].map(() => refusal(() => viewport.render()));
  return { isAsked, errors };
}

export function spread(times) {
  const sorted = [...times].sort((a, b) => a - b);
  const at = (share) => sorted[Math.min(sorted.length - 1, Math.floor(share * sorted.length))];
  return { mean: times.reduce((sum, time) => sum + time, 0) / times.length, median: at(0.5), p95: at(0.95), worst: at(1) };
}
