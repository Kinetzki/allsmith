import "./shapes.css";

import { type ReactNode, useId } from "react";

import type { Footprint } from "../contract";
import type { Failure } from "../ipc/failure";
import { addShape } from "../state/session";
import { Button } from "../ui";
import { useShapeAction } from "./useShapeAction";

interface ChooseShapeProps {
  footprint: Footprint;
  /** What a click brings about, or for which components. */
  hint?: string;
  /** Hears of a refusal when the button is gone, because the user has gone on to something else. */
  onLost(failure: Failure): void;
  /** What the footprint has already. */
  children?: ReactNode;
}

/** Asks for a STEP file, whose 3D shape comes to those that the footprint has. */
export function ChooseShape({ footprint, hint, onLost, children }: ChooseShapeProps) {
  const id = useId();
  const { busy, reason, run } = useShapeAction(onLost);
  const note = reason ?? (busy ? "A large file takes a while to read." : hint);
  return (
    <div className="ui-field sh-shapes" role="group" aria-labelledby={`${id}-label`}>
      <span className="ui-field-label" id={`${id}-label`}>
        3D shape
      </span>
      <div className="ui-field-control">
        {children}
        <Button
          disabled={busy}
          aria-describedby={note ? `${id}-note` : undefined}
          onClick={() => run(() => addShape(footprint.id))}
        >
          Choose a file…
        </Button>
        {note && (
          <p id={`${id}-note`} className={reason ? "ui-field-error" : "ui-field-hint"} role={reason ? "alert" : undefined}>
            {note}
          </p>
        )}
      </div>
    </div>
  );
}
