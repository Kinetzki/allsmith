import { useState } from "react";

import type { Projection, StandardView } from "../../shared/renderer/types";
import { IconButton, Menu } from "../../shared/ui";
import { VIEW_KEYS } from "./useNavigation";
import type { ViewportController } from "./ViewportController";

const NAMES: Record<StandardView, string> = {
  front: "Front",
  back: "Back",
  left: "Left",
  right: "Right",
  top: "Top",
  bottom: "Bottom",
  isometric: "Isometric",
};

export function ViewControls({ controller }: { controller: ViewportController }) {
  const [projection, setProjection] = useState<Projection>("orthographic");
  const other = projection === "orthographic" ? "perspective" : "orthographic";
  return (
    <div className="cv-controls ui-toolbar" role="toolbar" aria-label="View">
      <Menu
        label="View"
        accessibleName="Standard views"
        align="end"
        entries={Object.entries(VIEW_KEYS).map(([key, view]) => ({
          type: "item",
          label: NAMES[view],
          shortcut: key,
          run: () => controller.setStandardView(view),
        }))}
      />
      <IconButton
        icon={projection}
        label={`Switch to ${other} view`}
        onClick={() => {
          controller.setProjection(other);
          setProjection(other);
        }}
      />
      <IconButton icon="fit" label="Fit the model in the window" shortcut="F" onClick={() => controller.fit()} />
    </div>
  );
}
