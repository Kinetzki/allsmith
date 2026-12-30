import { useSyncExternalStore } from "react";

import type { StandardView } from "../../shared/renderer/types";
import { Button, IconButton, Menu, type MenuEntry } from "../../shared/ui";
import type { HiddenBodies } from "./hiddenBodies";
import type { SectionView } from "./section/setting";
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

const SECTION_HELP =
  "Section: cuts the model open, but only in this view. Where bodies lie in one another, the cut can have the colour of either.";

interface ViewControlsProps {
  controller: ViewportController;
  hiding: HiddenBodies;
  section: SectionView;
}

export function ViewControls({ controller, hiding, section }: ViewControlsProps) {
  const projection = useSyncExternalStore(controller.onCamera, controller.getProjection);
  const other = projection === "orthographic" ? "perspective" : "orthographic";
  const { count, hasSelection, hideSelection, showOnlySelection, showEverything } = hiding;
  const standardViews = Object.entries(VIEW_KEYS).map<MenuEntry>(([key, view]) => ({
    type: "item",
    label: NAMES[view],
    shortcut: key,
    run: () => controller.setStandardView(view),
  }));
  return (
    <>
      <div className="cv-controls ui-toolbar" role="toolbar" aria-label="View">
        <Menu
          label="View"
          accessibleName="Standard views, hide and show"
          align="end"
          entries={[
            ...standardViews,
            { type: "separator" },
            { type: "item", label: "Hide selection", shortcut: "H", disabled: !hasSelection, run: hideSelection },
            { type: "item", label: "Show only selection", shortcut: "I", disabled: !hasSelection, run: showOnlySelection },
            { type: "item", label: "Show everything", shortcut: "Shift+H", disabled: count === 0, run: showEverything },
          ]}
        />
        <IconButton
          icon={projection}
          label={`Switch to ${other} view`}
          onClick={() => controller.setProjection(other)}
        />
        <IconButton icon="fit" label="Fit the model in the window" shortcut="F" onClick={() => controller.fit()} />
        <IconButton
          icon="section_view"
          label="Section"
          title={SECTION_HELP}
          active={section.isOn}
          disabled={!section.isPossible}
          onClick={() => section.switchTo(!section.isOn)}
        />
      </div>
      {count > 0 && (
        <div className="cv-controls">
          <Button icon="hidden" variant="quiet" title="Show everything (Shift+H)" onClick={showEverything}>
            {count} hidden
          </Button>
        </div>
      )}
    </>
  );
}
