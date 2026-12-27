import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { CanvasFrame } from "./CanvasFrame";
import { isPicture } from "./overPicture";
import type { CanvasRendering } from "./useRenderer";

describe("a picture that is pressed", () => {
  it("is known as one, and what lies over it is not", () => {
    const rendering: CanvasRendering<unknown> = {
      state: { type: "starting" },
      controller: undefined,
      attempt: 0,
      retry: () => undefined,
    };
    render(
      <CanvasFrame
        pane={{ current: null }}
        canvas={{ current: null }}
        rendering={rendering}
        name="The schematic"
        controls={<button type="button">Fit</button>}
        failure={undefined}
      />,
    );
    expect([screen.getByRole("application"), screen.getByRole("button"), null].map(isPicture)).toEqual([
      true,
      false,
      false,
    ]);
  });
});
