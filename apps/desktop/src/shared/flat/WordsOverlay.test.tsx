import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { FakeFlatRenderer } from "../../../test/support/fakeFlatRenderer";
import type { Turn } from "../contract";
import { FlatController } from "./FlatController";
import type { Words } from "./tool";
import { WordsOverlay } from "./WordsOverlay";

/** How words stand over a picture that shows a millimetre as 5 pixels, and (0, 0) at 600 pixels from the top. */
function shown(words: Partial<Words>): CSSStyleDeclaration {
  const controller = new FlatController(new FakeFlatRenderer(), () => undefined);
  controller.showPicture(new TextEncoder().encode("{}"));
  const some: Words = { text: "SDA", at: [10, 20], turn: 0, isAbove: true, size: 1.4, color: [1, 2, 3, 255], ...words };
  controller.overlay.show({ words: [some] });
  const { container } = render(<WordsOverlay controller={controller} />);
  const element = container.querySelector("p");
  if (!element) throw new Error("No words are shown.");
  return element.style;
}

describe("words that follow the pointer", () => {
  it("stand at their place, as large as in the picture", () => {
    const { left, top, fontSize, color } = shown({});
    // A capital letter has seven tenths of the height of the font.
    expect([left, top, fontSize, color]).toEqual(["50px", "500px", "10px", "rgb(1, 2, 3)"]);
  });

  // The first two say which part of the words lies at their place, from the left and from the top.
  it.each<[Turn, boolean, string, string, string]>([
    [0, true, "0%", "100%", "0deg"],
    [90, true, "0%", "100%", "-90deg"],
    [180, true, "100%", "100%", "0deg"],
    [270, true, "100%", "100%", "-90deg"],
    [0, false, "0%", "50%", "0deg"],
    [90, false, "0%", "50%", "-90deg"],
    [180, false, "100%", "50%", "0deg"],
    [270, false, "100%", "50%", "-90deg"],
  ])("that run at %i degrees, above a line: %s", (turn, isAbove, across, down, angle) => {
    const { transform, transformOrigin } = shown({ turn, isAbove });
    expect(transformOrigin).toBe(`${across} ${down}`);
    expect(transform).toBe(`translate(-${across}, -${down}) rotate(${angle})`);
  });

  it.each<[Turn, "front" | "back", string]>([
    [0, "front", "rotate(0deg)"],
    [90, "front", "rotate(-90deg)"],
    [180, "front", "rotate(-180deg)"],
    [0, "back", "rotate(0deg) scaleX(-1)"],
    [270, "back", "rotate(-270deg) scaleX(-1)"],
  ])("lie around their place on a board: turned by %i degrees on the %s", (turn, side, turning) => {
    const { transform, transformOrigin, textAlign } = shown({ turn, side });
    expect([transform, transformOrigin, textAlign]).toEqual([`translate(-50%, -50%) ${turning}`, "50% 50%", "center"]);
  });
});
