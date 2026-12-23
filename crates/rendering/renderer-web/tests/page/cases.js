import { SIZE, after, countMemory, fetchScene, gpuFinished, loseDevice, nextFrame, readCanvas } from "./harness.js";

const center = [SIZE.width / 2, SIZE.height / 2];

/** Two cubes, seen from the front, with the left one selected. */
export async function draws({ viewport, canvas, graphics }) {
  viewport.setScene(await fetchScene("two-cubes"));
  viewport.setStandardView("front");
  viewport.render();
  const plain = readCanvas(canvas);
  const picks = { left: viewport.pick(400, 450), right: viewport.pick(1200, 450), nothing: viewport.pick(5, 5) };
  viewport.setHighlight(undefined, [picks.left]);
  viewport.render();
  const selected = readCanvas(canvas);
  viewport.removeBody("right");
  viewport.render();
  const removed = readCanvas(canvas);

  let rejected = "";
  try {
    viewport.setScene(new Uint8Array([1, 2, 3, 4]));
  } catch (error) {
    rejected = error.message;
  }
  viewport.render();
  return {
    backend: viewport.backend,
    adapter: graphics.adapter,
    picks,
    rejected,
    viewProjection: Array.from(viewport.viewProjection()),
    pixels: {
      background: plain(5, 5),
      left: plain(400, 450),
      right: plain(1200, 450),
      selected: selected(400, 450),
      unselected: selected(1200, 450),
      removed: removed(1200, 450),
      afterRejection: readCanvas(canvas)(400, 450),
    },
  };
}

/** Takes the graphics device away and draws again when the viewport asks for it. */
export async function recovers({ viewport, canvas, graphics, redraw }) {
  viewport.setScene(await fetchScene("two-cubes"));
  viewport.setStandardView("front");
  viewport.render();
  const before = readCanvas(canvas)(400, 450);
  const restore = loseDevice(graphics);
  // The viewport has not heard of the loss yet, so this frame meets a device that is already gone.
  viewport.render();
  await after(100);
  viewport.render();
  restore();
  const isAsked = await Promise.race([redraw.then(() => true), after(10_000)]);
  viewport.render();
  return { isAsked, before, after: readCanvas(canvas)(400, 450) };
}

/** Takes the graphics device away for good. */
export async function givesUp({ viewport, graphics, redraw }) {
  viewport.setScene(await fetchScene("two-cubes"));
  viewport.render();
  GPU.prototype.requestAdapter = async () => null;
  loseDevice(graphics);
  return announcement(viewport, redraw);
}

/** Makes the graphics device report an error between two frames. */
export async function fails({ viewport, graphics, redraw }) {
  viewport.setScene(await fetchScene("two-cubes"));
  viewport.render();
  graphics.device.createBuffer({ size: 4, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.MAP_WRITE });
  return announcement(viewport, redraw);
}

/** Whether the viewport asks for a frame, and what this and the next one say. */
async function announcement(viewport, redraw) {
  const isAsked = await Promise.race([redraw.then(() => true), after(10_000)]);
  const errors = [0, 1].map(() => {
    try {
      viewport.render();
      return "";
    } catch (error) {
      return error.message;
    }
  });
  return { isAsked, errors };
}

/** Measures the graphics memory in use before and after the window changed its size and bodies were replaced. */
export async function releases({ viewport, graphics }) {
  const memory = countMemory();
  viewport.setScene(await fetchScene("two-cubes"));
  viewport.render();
  const shown = memory();
  for (let step = 20; step >= 0; step -= 1) {
    viewport.resize(SIZE.width - step, SIZE.height, 1);
    viewport.render();
  }
  const resized = memory();
  viewport.updateBodies(await fetchScene("two-cubes"));
  viewport.render();
  const updated = memory();
  let isDestroyed = false;
  graphics.device.destroy = () => {
    isDestroyed = true;
  };
  viewport.free();
  return { shown, resized, updated, isDestroyed };
}

/** Orbits the large assembly, first one finished frame at a time, then paced by the display. */
export async function orbits({ viewport, graphics }) {
  const bytes = await fetchScene("large-assembly");
  const loadStart = performance.now();
  viewport.setScene(bytes);
  viewport.setStandardView("isometric");
  viewport.setProjection("perspective");
  viewport.fit();
  viewport.render();
  await gpuFinished(graphics);
  const load = performance.now() - loadStart;

  const finished = [];
  const submitting = [];
  for (let frame = 0; frame < 120; frame += 1) {
    const start = performance.now();
    viewport.orbit(3, frame % 60 < 30 ? 1 : -1);
    viewport.render();
    submitting.push(performance.now() - start);
    await gpuFinished(graphics);
    finished.push(performance.now() - start);
  }

  const intervals = [];
  await nextFrame();
  let last = await nextFrame();
  for (let frame = 0; frame < 240; frame += 1) {
    viewport.orbit(3, 0);
    viewport.render();
    const now = await nextFrame();
    intervals.push(now - last);
    last = now;
  }

  const pickStart = performance.now();
  viewport.pick(...center);
  const firstPick = performance.now() - pickStart;
  const pickAgain = performance.now();
  for (let count = 0; count < 100; count += 1) viewport.pick(center[0] + count, center[1]);
  return {
    backend: viewport.backend,
    adapter: graphics.adapter,
    sceneMegabytes: bytes.length / 1e6,
    load,
    submitting: spread(submitting),
    finished: spread(finished),
    intervals: spread(intervals),
    firstPick,
    pick: (performance.now() - pickAgain) / 100,
  };
}

function spread(times) {
  const sorted = [...times].sort((a, b) => a - b);
  const at = (share) => sorted[Math.min(sorted.length - 1, Math.floor(share * sorted.length))];
  return { mean: times.reduce((sum, time) => sum + time, 0) / times.length, median: at(0.5), p95: at(0.95), worst: at(1) };
}
