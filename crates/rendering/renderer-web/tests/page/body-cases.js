import {
  SIZE,
  announcement,
  countMemory,
  countUploads,
  deviceLostForGood,
  fetchScene,
  gpuFinished,
  look,
  nextFrame,
  readCanvas,
  recovery,
  refusal,
  spread,
} from "./harness.js";

export { Viewport as View } from "/wasm/allsmith_renderer_web.js";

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

export async function recovers(opened) {
  await showCubes(opened);
  return recovery(opened, [400, 450]);
}

export async function givesUp(opened) {
  await showCubes(opened);
  return deviceLostForGood(opened);
}

/** Makes the graphics device report an error between two frames. */
export async function fails(opened) {
  await showCubes(opened);
  const usage = GPUBufferUsage.MAP_READ | GPUBufferUsage.MAP_WRITE;
  opened.graphics.device.createBuffer({ size: 4, usage });
  return announcement(opened);
}

async function showCubes({ viewport }) {
  viewport.setScene(await fetchScene("two-cubes"));
  viewport.setStandardView("front");
  viewport.render();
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

/** The board with its components from above, before and after one of them moved by 5 mm. */
export async function showsComponents(opened) {
  const { viewport } = opened;
  viewport.setScene(await fetchScene("components"));
  viewport.setStandardView("top");
  const matrix = viewport.viewProjection();
  const pixel = (x, y) => {
    const clip = [0, 1].map((row) => matrix[row] * x + matrix[4 + row] * y + matrix[12 + row]);
    return [Math.floor(((clip[0] + 1) / 2) * SIZE.width), Math.floor(((1 - clip[1]) / 2) * SIZE.height)];
  };
  const before = look(opened, { chip: pixel(10, 10), can: pixel(60, 20) });
  viewport.setHighlight(undefined, ["component-0", "nobody"].map((body) => ({ body, kind: "body", index: 0 })));
  const highlighted = look(opened, { selected: pixel(10, 10), sameShape: pixel(130, 40) });
  viewport.updateBodies(await fetchScene("moved"));
  const after = look(opened, { left: pixel(10, 10), moved: pixel(10, 15) });
  const unknown = await fetchScene("unknown");
  const refused = refusal(() => viewport.updateBodies(unknown));
  const { afterRefusal } = look(opened, { afterRefusal: pixel(10, 15) });
  return { refusal: refused, pixels: { ...before, ...highlighted, ...after, afterRefusal } };
}

/** Counts the bytes that bodies take in graphics memory, and those that are sent there for a moved one. */
export async function sharesShapes({ viewport }) {
  viewport.render();
  const [memory, uploads] = [countMemory(), countUploads()];
  const held = () => {
    viewport.render();
    return memory();
  };
  const sent = (action) => {
    const before = uploads();
    action();
    viewport.render();
    return uploads() - before;
  };
  viewport.setScene(await fetchScene("components"));
  viewport.setStandardView("top");
  const shown = held();
  const everyFrame = sent(() => {});
  const update = await fetchScene("moved");
  const sentForMoved = sent(() => viewport.updateBodies(update)) - everyFrame;
  const moved = held();
  const alike = JSON.parse(new TextDecoder().decode(await fetchScene("alike")));
  const last = alike.pop();
  for (const id of alike) viewport.removeBody(id);
  const oneLeft = held();
  viewport.removeBody(last);
  const noneLeft = held();
  viewport.setScene(await fetchScene("nothing"));
  return { shown, sentForMoved, moved, oneLeft, noneLeft, empty: held() };
}

/** Orbits a scene, first one finished frame at a time, then paced by the display. */
export async function orbits({ viewport, graphics }) {
  const bytes = await fetchScene("bodies");
  const loadStart = performance.now();
  viewport.setScene(bytes);
  viewport.setStandardView("isometric");
  viewport.setProjection("perspective");
  viewport.fit();
  viewport.render();
  await gpuFinished(graphics);
  const load = performance.now() - loadStart;

  const update = await fetchScene("moved");
  await nextFrame();
  const moveStart = performance.now();
  viewport.updateBodies(update);
  viewport.render();
  await gpuFinished(graphics);
  const move = performance.now() - moveStart;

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
    move,
    submitting: spread(submitting),
    finished: spread(finished),
    intervals: spread(intervals),
    firstPick,
    pick: (performance.now() - pickAgain) / 100,
  };
}
