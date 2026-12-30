import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";

import { createWasmFlatRenderer, createWasmRenderer } from "../src/shared/renderer/wasm";
import { dropPartRequest } from "../src/shared/state/partRequest";
import { selection } from "../src/shared/state/selection";
import { leaveProject } from "../src/shared/state/session";
import { closeDocuments } from "../src/shared/state/workspace";

vi.mock("../src/shared/renderer/wasm", () => {
  const refuse = () => Promise.reject(new Error("There is no graphics device in a test."));
  return { createWasmRenderer: vi.fn(refuse), createWasmFlatRenderer: vi.fn(refuse) };
});

afterEach(async () => {
  cleanup();
  // Listeners are removed after the components are gone, which still needs the mocked app.
  await new Promise((resolve) => setTimeout(resolve, 0));
  leaveProject();
  closeDocuments();
  selection.set({ request: null });
  dropPartRequest();
  clearMocks();
  // A renderer that no view took must not reach the next test.
  vi.mocked(createWasmRenderer).mockReset();
  vi.mocked(createWasmFlatRenderer).mockReset();
});

// jsdom lays nothing out and has no modal dialogs, so what the app needs of them is filled in here.
window.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};
window.matchMedia ??= (query: string) =>
  ({ matches: false, media: query, addEventListener() {}, removeEventListener() {} }) as unknown as MediaQueryList;
const focusedBefore = new WeakMap<HTMLDialogElement, Element | null>();
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.open = true;
  focusedBefore.set(this, document.activeElement);
  const first = this.querySelector<HTMLElement>("button:enabled, input:enabled, select:enabled, textarea:enabled");
  (this.querySelector<HTMLElement>("[autofocus]:enabled") ?? first)?.focus();
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  if (!this.open) return;
  this.open = false;
  const before = focusedBefore.get(this);
  if (this.isConnected && before instanceof HTMLElement) before.focus();
  setTimeout(() => this.dispatchEvent(new Event("close")));
};
// Web views answer with a promise since version 150. React would call it if an effect returned it.
Element.prototype.scrollIntoView ??= () => Promise.resolve();
Element.prototype.setPointerCapture ??= () => undefined;
Element.prototype.releasePointerCapture ??= () => undefined;
