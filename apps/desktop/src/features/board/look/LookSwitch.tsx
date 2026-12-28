import type { BoardLook } from "../../../shared/contract";
import { Button } from "../../../shared/ui";

const NAMES: [BoardLook, string][] = [
  ["2d", "2D"],
  ["3d", "3D"],
];

export function LookSwitch({ look, onChange }: { look: BoardLook; onChange(look: BoardLook): void }) {
  return (
    <div className="cv-controls ui-toolbar" role="group" aria-label="Show the board in">
      {NAMES.map(([one, name]) => (
        <Button
          key={one}
          variant="quiet"
          aria-pressed={one === look}
          title={one === look ? undefined : `Show the board in ${name} (Alt+3)`}
          onClick={() => onChange(one)}
        >
          {name}
        </Button>
      ))}
    </div>
  );
}
