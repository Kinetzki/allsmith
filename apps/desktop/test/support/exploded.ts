import { fireEvent, screen } from "@testing-library/react";

import type { FakeRenderer } from "./fakeRenderer";
import { settle } from "./open";

type Place = Pick<typeof screen, "getByRole" | "queryByRole">;

export const switchOf = (place: Place = screen) =>
  place.getByRole<HTMLButtonElement>("button", { name: /^Exploded view/ });

export const sliderOf = (place: Place = screen) => place.queryByRole<HTMLInputElement>("slider", { name: "Exploded" });

export async function switchView(place?: Place): Promise<void> {
  fireEvent.click(switchOf(place));
  await settle();
  await settle();
}

export function drag(percent: number, place?: Place): void {
  const slider = sliderOf(place);
  if (!slider) throw new Error("The assembly is put together.");
  fireEvent.change(slider, { target: { value: String(percent) } });
}

/** How far apart the slider says the parts are, or nothing while there is none. */
export const percentIn = (place?: Place) => sliderOf(place)?.value;

/** What the renderer was told since `from`, apart from what it is told after every change. */
export const toldSince = (renderer: FakeRenderer, from: number) =>
  renderer.calls
    .slice(from)
    .filter(({ name }) => name !== "render" && name !== "setHighlight")
    .map(({ name, args }) => [name, ...args]);
