import {
  SIZE,
  countMemory,
  countUploads,
  deviceLostForGood,
  fetchScene,
  gpuFinished,
  look,
  nextFrame,
  recovery,
  refusal,
  spread,
} from "./harness.js";

export { FlatViewport as View } from "/wasm/allsmith_renderer_web.js";

const center = [SIZE.width / 2, SIZE.height / 2];

/**
 * A pad beside an area with a track, first as it is, then with highlights, then with nothing but the track lit, and at
 * last with the track in another place.
 */
export async function draws(opened) {
  const { viewport } = opened;
  const places = { background: [5, 5], pad: [500, 450], track: [1200, 450], area: [1200, 600], later: [1200, 300] };
  const pick = () => Object.fromEntries(Object.entries(places).map(([name, place]) => [name, viewport.pick(...place)]));

  viewport.update(await fetchScene("page"));
  const first = { pixels: look(opened, places), picks: pick(), marks: viewport.marks() };
  viewport.setHighlight(first.picks.track[0], first.picks.pad);
  const highlighted = look(opened, places);
  viewport.setHighlight(undefined, []);
  viewport.setLit(first.picks.track.slice(0, 1));
  const lit = look(opened, places);
  viewport.setLit([]);

  const unreadable = refusal(() => viewport.update(new Uint8Array([1, 2, 3])));
  const strange = await fetchScene("strange");
  const unfit = refusal(() => viewport.update(strange));
  const refused = { unreadable, unfit, pixels: look(opened, places), marks: viewport.marks() };

  viewport.update(await fetchScene("next"));
  const next = { pixels: look(opened, places), picks: pick(), marks: viewport.marks() };

  const middle = Array.from(viewport.position(...center));
  viewport.pan(100, 50);
  viewport.zoom(2, ...center);
  const moved = Array.from(viewport.position(...center));
  viewport.show(40, 0, 1, false);
  const shown = Array.from(viewport.position(...center));
  viewport.fit();
  const fitted = Array.from(viewport.position(...center));
  viewport.clear();
  const cleared = { pixels: look(opened, places), picks: pick(), marks: viewport.marks() };
  return { backend: viewport.backend, first, highlighted, lit, refused, next, middle, moved, shown, fitted, cleared };
}

/** Takes the graphics device away from a picture with everything that it can consist of. */
export async function recovers(opened) {
  const { viewport } = opened;
  const places = { pad: [460, 510], grid: [700, 250], preview: [675, 790], guide: [160, 652] };
  viewport.update(await fetchScene("page"));
  viewport.setGrid(5);
  viewport.setPreview(await fetchScene("symbol"));
  viewport.placePreview(-10, -30, 90, true, 0, 0);
  viewport.setGuides(Uint8Array.of(255, 0, 0, 255), Uint32Array.of(1), Float32Array.of(-70, -20, -60, -20, 1));
  const before = look(opened, places);
  const { isAsked } = await recovery(opened, places.pad);
  return { isAsked, before, after: look(opened, places) };
}

export async function givesUp(opened) {
  opened.viewport.update(await fetchScene("page"));
  opened.viewport.render();
  return deviceLostForGood(opened);
}

/** Measures what is sent to the graphics device and what stays there while the scene and the window change. */
export async function uploads({ viewport, graphics }) {
  const [memory, sent] = [countMemory(), countUploads()];
  viewport.update(await fetchScene("board"));
  viewport.render();
  const board = { sent: sent(), memory: memory() };
  viewport.pan(5, 5);
  viewport.render();
  const panned = { sent: sent() - board.sent };
  const before = sent();
  viewport.update(await fetchScene("moved"));
  viewport.render();
  const moved = { sent: sent() - before, memory: memory() };
  for (let step = 20; step >= 0; step -= 1) {
    viewport.resize(SIZE.width - step, SIZE.height, 1);
    viewport.render();
  }
  const resized = { memory: memory() };
  viewport.clear();
  viewport.render();
  const cleared = { memory: memory() };
  let isDestroyed = false;
  graphics.device.destroy = () => {
    isDestroyed = true;
  };
  viewport.free();
  return { board, panned, moved, resized, cleared, isDestroyed };
}

/** Zooms in, back and beyond around a wandering pointer, and pans all the time. */
function move(viewport, frame) {
  const isNearing = frame % 80 < 40;
  const pointer = [center[0] + 300 * Math.sin(frame / 7), center[1] + 200 * Math.cos(frame / 11)];
  viewport.pan(isNearing ? 6 : -6, isNearing ? 3 : -3);
  viewport.zoom(isNearing ? 1.04 : 1 / 1.04, ...pointer);
}

/** Moves through the large board, first one finished frame at a time, then paced by the display. */
export async function moves({ viewport, graphics }) {
  const bytes = await fetchScene("board");
  const loadStart = performance.now();
  viewport.update(bytes);
  viewport.render();
  await gpuFinished(graphics);
  const load = performance.now() - loadStart;

  const finished = [];
  const submitting = [];
  for (let frame = 0; frame < 240; frame += 1) {
    const start = performance.now();
    move(viewport, frame);
    viewport.render();
    submitting.push(performance.now() - start);
    await gpuFinished(graphics);
    finished.push(performance.now() - start);
  }

  const intervals = [];
  await nextFrame();
  let last = await nextFrame();
  for (let frame = 0; frame < 240; frame += 1) {
    move(viewport, frame);
    viewport.render();
    const now = await nextFrame();
    intervals.push(now - last);
    last = now;
  }

  viewport.fit();
  const pickStart = performance.now();
  viewport.pick(...center);
  const firstPick = performance.now() - pickStart;
  const picks = [];
  for (let count = 0; count < 400; count += 1) {
    const start = performance.now();
    viewport.pick(200 + count * 3, center[1]);
    picks.push(performance.now() - start);
  }
  return {
    backend: viewport.backend,
    adapter: graphics.adapter,
    sceneMegabytes: bytes.length / 1e6,
    load,
    submitting: spread(submitting),
    finished: spread(finished),
    intervals: spread(intervals),
    firstPick,
    pick: spread(picks),
  };
}

/** Drags a track of the large board: every frame brings one changed piece, looks under the pointer and highlights. */
export async function drags({ viewport, graphics }) {
  viewport.update(await fetchScene("board"));
  const updates = [await fetchScene("moved"), await fetchScene("moved-back")];
  viewport.pick(...center);
  viewport.render();
  await gpuFinished(graphics);

  const times = { update: [], pick: [], highlight: [], render: [], finished: [] };
  const timed = (step, action) => {
    const start = performance.now();
    const result = action();
    times[step].push(performance.now() - start);
    return result;
  };
  for (let frame = 0; frame < 120; frame += 1) {
    const start = performance.now();
    timed("update", () => viewport.update(updates[frame % 2]));
    const [hover] = timed("pick", () => viewport.pick(center[0] + frame, center[1]));
    timed("highlight", () => viewport.setHighlight(hover, ["front-tracks-1/7"]));
    timed("render", () => viewport.render());
    await gpuFinished(graphics);
    times.finished.push(performance.now() - start);
  }
  const spreads = Object.entries(times).map(([step, durations]) => [step, spread(durations)]);
  return { updateMegabytes: updates[0].length / 1e6, ...Object.fromEntries(spreads) };
}
