import { Button } from "../../../shared/ui";
import type { BoardLook } from "./look";

const LOOKS: BoardLook[] = ["2D", "3D"];

export function LookSwitch({ look, onChange }: { look: BoardLook; onChange(look: BoardLook): void }) {
  return (
    <div className="cv-controls ui-toolbar" role="group" aria-label="Show the board in">
      {LOOKS.map((one) => (
        <Button
          key={one}
          variant="quiet"
          aria-pressed={one === look}
          title={one === look ? undefined : `Show the board in ${one} (Alt+3)`}
          onClick={() => onChange(one)}
        >
          {one}
        </Button>
      ))}
    </div>
  );
}
