import {
  SIZE,
  countMemory,
  countUploads,
  fetchScene,
  gpuFinished,
  look,
  nextFrame,
  refusal,
  spread,
} from "./harness.js";

export { FlatViewport as View } from "/wasm/allsmith_renderer_web.js";

const NOTHING = [new Uint8Array(), new Uint32Array(), new Float32Array()];

/** What does not fit together, as arguments of `setGuides`. */
const MISFITS = {
  "a colour of three bytes": [new Uint8Array(3), Uint32Array.of(1), new Float32Array(5)],
  "a colour without a count": [new Uint8Array(8), Uint32Array.of(1), new Float32Array(5)],
  "a count without a colour": [new Uint8Array(4), Uint32Array.of(1, 1), new Float32Array(10)],
  "a stroke of four numbers": [new Uint8Array(4), Uint32Array.of(1), new Float32Array(4)],
  "too few strokes": [new Uint8Array(4), Uint32Array.of(2), new Float32Array(5)],
  "far too few strokes": [new Uint8Array(8), Uint32Array.of(2 ** 32 - 1, 2), new Float32Array(5)],
  "too many strokes": [new Uint8Array(4), Uint32Array.of(1), new Float32Array(10)],
  "strokes without a colour": [new Uint8Array(), new Uint32Array(), new Float32Array(5)],
};

/** One round of everything that follows the pointer. */
export async function follows(opened) {
  const { viewport } = opened;
  const places = {
    background: [300, 620],
    grid: [700, 250],
    pad: [460, 510],
    carried: [460, 110],
    unplaced: [860, 430],
    preview: [675, 790],
    first: [160, 652],
    second: [160, 711],
    above: [460, 391],
    later: [1220, 304],
  };
  const pick = () => [viewport.pick(...places.pad), viewport.pick(...places.carried)];

  viewport.update(await fetchScene("page"));
  viewport.setGrid(5);
  viewport.setPreview(await fetchScene("symbol"));
  viewport.placePreview(-10, -30, 90, true, 0, 0);
  const strokes = Float32Array.of(-70, -20, -60, -20, 1, -70, -26, -60, -26, 1, -38, 6, -22, 6, 1);
  viewport.setGuides(Uint8Array.of(255, 0, 0, 255, 0, 255, 255, 255), Uint32Array.of(1, 2), strokes);
  const placed = look(opened, places);

  viewport.lift(["pad", "nowhere"]);
  viewport.placePreview(0, 40, 0, false, 0, 0);
  const lifted = { pixels: look(opened, places), picks: pick() };
  viewport.update(await fetchScene("next"));
  const updated = { pixels: look(opened, places), picks: pick() };

  const strange = await fetchScene("strange");
  const refused = {
    unreadable: refusal(() => viewport.setPreview(new Uint8Array([1, 2, 3]))),
    unfit: refusal(() => viewport.setPreview(strange)),
    endless: refusal(() =>
      viewport.setGuides(new Uint8Array(4), Uint32Array.of(1), Float32Array.of(0, 0, Infinity, 0, 1)),
    ),
    misfits: Object.fromEntries(
      Object.entries(MISFITS).map(([name, guides]) => [name, refusal(() => viewport.setGuides(...guides))]),
    ),
    pixels: look(opened, places),
  };

  viewport.clearPreview();
  const dropped = { pixels: look(opened, places), picks: pick() };
  viewport.setGuides(...NOTHING);
  viewport.setGrid(undefined);
  const plain = look(opened, places);

  viewport.show(40, 0, 10, true);
  const [middle, beside] = [0, 1].map((step) => viewport.position(SIZE.width / 2 + step, SIZE.height / 2));
  viewport.pan(0, 10);
  viewport.setGrid(5);
  const pixels = look(opened, { point: [800, 460], "place of the point in a picture upside down": [800, 439] });
  const close = { middle: Array.from(middle), pixel: beside[0] - middle[0], pixels };
  return { backend: viewport.backend, placed, lifted, updated, refused, dropped, plain, close };
}

const numbersBelow = (length) => Array.from({ length }, (_, index) => index);

/** 20 components of the large board, each with 8 pads on all of the four copper layers and two texts. */
const COMPONENTS = [
  ...["back", "inner-2", "inner-1", "front"].flatMap((layer) =>
    numbersBelow(160).map((pad) => `${layer}-pads/${pad}`),
  ),
  ...numbersBelow(20).flatMap((text) => [`front-texts-0/${text}`, `front-texts-1/${text}`]),
];

/** 500 connection lines in two colours, from everywhere on the board to what is carried across it. */
function connections(x, y) {
  const strokes = new Float32Array(2500);
  for (const line of numbersBelow(500)) {
    strokes.set([(line * 7.3) % 160, (line * 3.1) % 100, x + (line % 20), y + (line % 8), 0], line * 5);
  }
  return [Uint8Array.of(0, 97, 112, 255, 200, 52, 52, 255), Uint32Array.of(400, 100), strokes];
}

/** Measures what is sent to the graphics device and what stays there while components are carried. */
export async function sends({ viewport }) {
  const [memory, sent] = [countMemory(), countUploads()];
  viewport.update(await fetchScene("board"));
  viewport.setGrid(1);
  viewport.render();
  const board = { memory: memory() };
  viewport.lift(COMPONENTS);
  viewport.render();
  let before = sent();
  viewport.placePreview(10, 5, 90, false, 80, 50);
  viewport.setGuides(...connections(10, 5));
  viewport.render();
  const carried = { sent: sent() - before };
  before = sent();
  viewport.update(await fetchScene("moved"));
  viewport.render();
  const updated = { sent: sent() - before };
  viewport.clearPreview();
  viewport.setGuides(...NOTHING);
  viewport.render();
  return { board, carried, updated, dropped: { memory: memory() } };
}

/** Pans the large board, and carries components with their connection lines over a grid on it, in turns. */
export async function carries({ viewport, graphics }) {
  viewport.update(await fetchScene("board"));
  viewport.render();
  await gpuFinished(graphics);

  const times = { panned: [], lift: [], lifted: [], place: [], guides: [], carried: [], dropped: [] };
  const timed = (step, action) => {
    const start = performance.now();
    action();
    times[step].push(performance.now() - start);
  };
  const frame = async (step, action) => {
    const start = performance.now();
    action();
    viewport.render();
    await gpuFinished(graphics);
    times[step].push(performance.now() - start);
    // As in the app, every frame is a task of its own. Within one, WebGL2 does not tell which uploads are done with,
    // and the module has to keep all of them.
    await nextFrame();
  };
  const lines = numbersBelow(30).map((step) => connections(step, step / 2));
  for (const _ of numbersBelow(10)) {
    for (const step of numbersBelow(30)) await frame("panned", () => viewport.pan(step % 2 ? 6 : -6, 0));
    viewport.setGrid(2.54);
    await frame("lifted", () => timed("lift", () => viewport.lift(COMPONENTS)));
    for (const step of numbersBelow(30)) {
      await frame("carried", () => {
        timed("place", () => viewport.placePreview(step, step / 2, 90 * (step % 4), step % 8 > 3, 80, 50));
        timed("guides", () => viewport.setGuides(...lines[step]));
      });
    }
    viewport.setGrid(undefined);
    await frame("dropped", () => {
      viewport.clearPreview();
      viewport.setGuides(...NOTHING);
    });
  }
  const spreads = Object.entries(times).map(([step, durations]) => [step, spread(durations)]);
  return { backend: viewport.backend, adapter: graphics.adapter, ...Object.fromEntries(spreads) };
}
