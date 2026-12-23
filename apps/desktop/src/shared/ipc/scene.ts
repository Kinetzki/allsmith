import type { SceneHeader } from "../contract";

interface SceneChanges {
  header: SceneHeader;
  /** The bodies that are new or different, in the renderer's own format. */
  bodies: Uint8Array;
}

export function decodeSceneChanges(buffer: ArrayBuffer): SceneChanges {
  const headerStart = 4;
  if (buffer.byteLength < headerStart) throw new Error("The model data is incomplete.");
  const headerLength = new DataView(buffer).getUint32(0, true);
  const headerEnd = headerStart + headerLength;
  if (headerEnd > buffer.byteLength) throw new Error("The model data is incomplete.");
  const header = JSON.parse(new TextDecoder().decode(new Uint8Array(buffer, headerStart, headerLength))) as SceneHeader;
  return { header, bodies: new Uint8Array(buffer, headerEnd) };
}
