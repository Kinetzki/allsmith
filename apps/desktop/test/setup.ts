import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";

import { selection } from "../src/shared/state/selection";
import { leaveProject } from "../src/shared/state/session";
import { openDocument } from "../src/shared/state/workspace";

vi.mock("../src/features/viewport/renderer/wasm", () => ({
  createWasmRenderer: vi.fn(() => Promise.reject(new Error("There is no graphics device in a test."))),
}));

afterEach(async () => {
  cleanup();
  // Listeners are removed after the components are gone, which still needs the mocked app.
  await new Promise((resolve) => setTimeout(resolve, 0));
  leaveProject();
  openDocument(null);
  selection.set({ request: null });
  clearMocks();
});

// jsdom lays nothing out and has no modal dialogs, so what the app needs of them is filled in here.
window.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};
window.matchMedia ??= (query: string) =>
  ({ matches: false, media: query, addEventListener() {}, removeEventListener() {} }) as unknown as MediaQueryList;
HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) {
  this.open = true;
  this.querySelector<HTMLElement>("button:enabled, input:enabled, select:enabled, textarea:enabled")?.focus();
};
HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) {
  if (!this.open) return;
  this.open = false;
  setTimeout(() => this.dispatchEvent(new Event("close")));
};
Element.prototype.setPointerCapture ??= () => undefined;
Element.prototype.releasePointerCapture ??= () => undefined;
