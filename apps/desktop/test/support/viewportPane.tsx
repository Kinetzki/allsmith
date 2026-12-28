import { render, screen } from "@testing-library/react";
import type { ComponentProps } from "react";
import { vi } from "vitest";

import { ViewportPane } from "../../src/features/viewport";
import type { CreateRenderer } from "../../src/shared/renderer/types";
import { FakeRenderer } from "./fakeRenderer";
import { settle } from "./open";

/** Shows a part or an assembly with a stand-in renderer. Frames run at once, so that a test sees what was drawn. */
export async function showPane(
  document: ComponentProps<typeof ViewportPane>["document"],
  renderer = new FakeRenderer(),
  create: CreateRenderer = () => Promise.resolve(renderer),
) {
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((draw) => {
    queueMicrotask(() => draw(0));
    return 1;
  });
  const view = render(<ViewportPane document={document} createRenderer={create} />);
  await settle();
  await settle();
  return { renderer, view, pane: screen.getByRole("application", { name: "3D view" }) };
}
