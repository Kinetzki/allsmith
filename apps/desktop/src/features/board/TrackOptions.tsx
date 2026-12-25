import { useState } from "react";

import { Button, LengthInput } from "../../shared/ui";
import { classOf } from "./model/netClasses";
import type { OpenBoard } from "./model/open";
import { chooseTrackWidth } from "./model/trackWidth";
import type { Tracking } from "./tools/track";

/** How wide the next pieces are: as the class of their net says, or as typed until that is taken back. */
export function TrackOptions({ open, doing }: { open: OpenBoard; doing: Tracking }) {
  const { project, board, trackWidth } = open;
  const [isEmpty, setEmpty] = useState(false);
  const { preview } = doing;
  const net = preview?.net ?? null;
  const { name, values } = classOf(board.rules, net);
  return (
    <div className="bd-options">
      <strong>{preview ? (net ?? "No net yet") : "Track"}</strong>
      <LengthInput
        label="Width"
        units={project.units}
        value={isEmpty ? undefined : (trackWidth ?? values.track_width)}
        onChange={(width) => {
          const isWidth = width !== undefined && width > 0;
          setEmpty(!isWidth);
          if (isWidth) chooseTrackWidth(board.id, width);
        }}
        hint={trackWidth === null ? `As the class ${name} says.` : undefined}
      />
      {trackWidth !== null && (
        <Button
          onClick={() => {
            setEmpty(false);
            chooseTrackWidth(board.id, null);
          }}
        >
          As the net class says
        </Button>
      )}
    </div>
  );
}
