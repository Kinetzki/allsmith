import type { Hiding } from "../../../shared/state/hiding";
import { IconButton } from "../../../shared/ui";

interface EyeProps {
  name: string;
  /** What pictures call its bodies starts like this. */
  bodies: string;
  hiding: Hiding;
}

/** Hides something in the 3D view and brings it back. */
export function Eye({ name, bodies, hiding: { hidden, hide, show } }: EyeProps) {
  const isHidden = hidden.includes(bodies);
  return (
    <span className={`pn-eye ${isHidden ? "pn-eye-closed" : ""}`}>
      <IconButton
        icon={isHidden ? "hidden" : "visible"}
        label={`${isHidden ? "Show" : "Hide"} ${name}`}
        onClick={() => (isHidden ? show(bodies) : hide([bodies]))}
      />
    </span>
  );
}
