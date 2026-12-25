import type { Project } from "../shared/contract";

export type Documents = Pick<Project, "circuits" | "boards" | "symbols" | "footprints">;

/** `scenes` holds complete updates for the first page and the first board, as Base64 text. */
export interface DrawnSample extends Documents {
  scenes: { page: string; board: string };
}

// A glob, because the Rust tests write the file: without it the window still builds, and the demo has no circuits.
const files = import.meta.glob<DrawnSample>("../generated/samples/electronics.json", { eager: true, import: "default" });

const NOTHING: Documents = { circuits: [], boards: [], symbols: [], footprints: [] };

/** Circuits and boards for the demo, with the pictures that go with them by the id of the page or board. */
export function readSample(sample: DrawnSample | undefined = Object.values(files)[0]) {
  if (!sample) return { documents: NOTHING, scenes: new Map<string, ArrayBuffer>() };
  const { scenes, ...documents } = sample;
  const pictures: [string | undefined, string][] = [
    [documents.circuits[0]?.pages[0]?.id, scenes.page],
    [documents.boards[0]?.id, scenes.board],
  ];
  const known = pictures.flatMap(([id, text]) => (id ? [[id, bytesOf(text)] as const] : []));
  return { documents, scenes: new Map(known) };
}

const bytesOf = (base64: string): ArrayBuffer =>
  Uint8Array.from(atob(base64), (character) => character.charCodeAt(0)).buffer;
