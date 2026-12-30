import {
  SIZE,
  after,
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

/**
 * Opens a second view on the same canvas and closes the first, as React does during development. Then more views come
 * and go on other canvases than the browser has WebGL2 contexts for.
 */
export async function outlivesOthers({ viewport: first, canvas, graphics }) {
  const { gl } = graphics;
  const View = first.constructor;
  const viewport = await View.create(canvas, () => {});
  first.free();
  viewport.resize(SIZE.width, SIZE.height, 1);
  const staying = { viewport, canvas };
  await showCubes(staying);
  const before = look(staying, { left: [400, 450] });
  for (let count = 0; count < 20; count += 1) {
    const other = document.body.appendChild(document.createElement("canvas"));
    const view = await View.create(other, () => {});
    other.remove();
    view.free();
  }
  await after(100);
  return { isLost: gl.isContextLost(), before, after: look(staying, { left: [400, 450] }) };
}

async function showCubes({ viewport }) {
  viewport.setScene(await fetchScene("two-cubes"));
  viewport.setStandardView("front");
  viewport.render();
}

/** Looks at the place of the right cube and at the one above it, before and while the cube goes up. */
export async function pullsApart(opened) {
  const { viewport } = opened;
  await showCubes(opened);
  const [inside, above] = [[1200, 450], [1200, 80]];
  const pick = () => ({ inside: viewport.pick(...inside), above: viewport.pick(...above) });
  viewport.setWays(["right"], new Float32Array([0, 0, 40]));
  const together = pick();
  viewport.explode(0.5);
  const pixels = look(opened, { left: [400, 450], inside, above });
  const halfway = pick();
  return { pixels, picks: { together, halfway }, refusal: refusal(() => viewport.setWays(["right"], new Float32Array(2))) };
}

/** Hides a cube with a smaller one behind it, and then cuts both open, looking and clicking at the same places. */
export async function hidesAndCuts(opened) {
  const { viewport } = opened;
  viewport.setScene(await fetchScene("rows"));
  viewport.setStandardView("front");
  const places = { middle: [400, 450], corner: [200, 250], right: [1200, 450] };
  const seen = () => ({
    pixels: look(opened, places),
    picks: Object.fromEntries(Object.entries(places).map(([name, place]) => [name, viewport.pick(...place)?.body])),
    extent: Array.from(viewport.extent() ?? []),
  });
  const whole = seen();
  viewport.setHidden(["left"]);
  const hidden = seen();
  viewport.setHidden([]);
  const cutAt = (y) => {
    viewport.setSection(new Float32Array([0, -1, 0, -y]));
    return seen();
  };
  const [cut, beyond] = [cutAt(10), cutAt(25)];
  const refusals = [3, 4].map((count) => refusal(() => viewport.setSection(new Float32Array(count))));
  const afterRefusals = seen();
  viewport.setSection(undefined);
  const closed = seen();
  viewport.setHidden(["left", "right", "behind"]);
  return { whole, hidden, cut, beyond, refusals, afterRefusals, closed, nothing: seen() };
}

/** Clicks on two colours of one face, turns away and goes back, and then shows a scene of the demo. */
export async function showsPaint(opened) {
  const { viewport } = opened;
  const view = () => Array.from(viewport.viewProjection());
  const [left, right] = [[600, 400], [1000, 500]];
  viewport.setScene(await fetchScene("painted"));
  viewport.setStandardView("top");
  const painted = look(opened, { left, right });
  const picks = { left: viewport.pick(...left), right: viewport.pick(...right) };

  const [camera, before] = [viewport.camera(), view()];
  viewport.orbit(200, 50);
  viewport.zoom(2, ...left);
  const turned = view();
  viewport.setCamera(camera);
  const views = { before, turned, back: view() };
  const refused = refusal(() => viewport.setCamera(camera.slice(1)));

  viewport.setScene(await fetchScene("demo"));
  viewport.fit();
  return { pixels: { ...painted, ...look(opened, { demo: center }) }, picks, views, refusal: refused };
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

export const orbits = (opened) => runs(opened, (viewport, frame) => viewport.orbit(3, frame % 60 < 30 ? 1 : -1));

/** Pulls a scene apart and puts it together again, each body on a way of its own. */
export async function explodes(opened) {
  const beginnings = JSON.parse(new TextDecoder().decode(await fetchScene("beginnings")));
  opened.viewport.setWays(beginnings, new Float32Array(beginnings.flatMap((_, index) => [index % 7, index % 11, index])));
  return runs(opened, (viewport, frame) => viewport.explode(Math.abs((frame % 120) - 60) / 60));
}

/** Moves a cut from one end of the large assembly to the other and back. */
export const cuts = (opened) =>
  runs(opened, (viewport, frame) =>
    viewport.setSection(new Float32Array([1, 0, 0, (370 * Math.abs((frame % 120) - 60)) / 60])),
  );

/** Changes the picture with `turn`, first one finished frame at a time, then paced by the display. */
async function runs({ viewport, graphics }, turn) {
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
    turn(viewport, frame);
    viewport.render();
    submitting.push(performance.now() - start);
    await gpuFinished(graphics);
    finished.push(performance.now() - start);
    // As in the app, every frame is a task of its own. Within one, WebGL2 does not tell which frames are done with, and
    // the module has to keep the memory of all of them.
    await nextFrame();
  }

  const intervals = [];
  await nextFrame();
  let last = await nextFrame();
  for (let frame = 0; frame < 240; frame += 1) {
    turn(viewport, frame);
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
