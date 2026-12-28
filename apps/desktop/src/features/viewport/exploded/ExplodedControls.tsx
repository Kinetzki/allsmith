import { useSyncExternalStore } from "react";

import { OVER_PICTURE } from "../../../shared/renderer/overPicture";
import { Button, Settling, Slider } from "../../../shared/ui";
import type { ViewportController } from "../ViewportController";
import type { ExplodedView } from "./setting";

const LABEL = "Exploded view";

/** Stands below the controls that every view has. Beside them it would push some of them out of a narrow view. */
export function ExplodedSwitch({ view: { share, missing, switchTo } }: { view: ExplodedView }) {
  const isOn = share !== undefined;
  return (
    <div className="cv-controls">
      <Button
        icon="exploded"
        variant="quiet"
        aria-pressed={isOn}
        disabled={missing !== false}
        title={missing ? `${LABEL}: ${missing}` : undefined}
        onClick={() => switchTo(!isOn)}
      >
        {LABEL}
      </Button>
    </div>
  );
}

interface ExplodedSliderProps {
  controller: ViewportController;
  share: number;
  onChange(share: number): void;
  /** The app has said that it cannot tell where the parts go. */
  hasFailed: boolean;
  /** What the pointer was on in the picture is no longer under it. */
  onPointerEnter(): void;
}

export function ExplodedSlider({ controller, share, onChange, hasFailed, onPointerEnter }: ExplodedSliderProps) {
  const isApart = useSyncExternalStore(controller.onCamera, controller.getIsApart);
  return (
    <div
      className="vp-exploded"
      {...OVER_PICTURE}
      onPointerEnter={onPointerEnter}
      onPointerMove={(event) => event.stopPropagation()}
    >
      {!isApart && !hasFailed && <Settling>Working out the order…</Settling>}
      <Slider label="Exploded" value={share} onChange={onChange} />
    </div>
  );
}
