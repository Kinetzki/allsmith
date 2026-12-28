import { useState } from "react";

import { Button, Dialog, LengthInput } from "../../shared/ui";
import { type Rest, ToolbarSelect } from "./ToolbarSelect";
import { chooseGrid, GRIDS, LARGEST_GRID, SMALLEST_GRID } from "./model/grid";
import type { OpenBoard } from "./model/open";

const OTHER = "other";

/** Distance of the points on which everything new is put. Always in millimetres, as board makers give it. */
export function GridChoice({ open: { project, board, grid }, rest }: { open: OpenBoard; rest: Rest }) {
  const [isAsking, setAsking] = useState(false);
  const steps = GRIDS.includes(grid) ? GRIDS : [...GRIDS, grid].toSorted((a, b) => b - a);
  return (
    <>
      <ToolbarSelect
        label="Grid"
        value={String(grid)}
        options={[...steps.map((step) => ({ value: String(step), label: `${step} mm` })), { value: OTHER, label: "Other…" }]}
        onChange={(value) => (value === OTHER ? setAsking(true) : chooseGrid(board.id, Number(value)))}
        {...rest}
      />
      {isAsking && (
        <GridDialog
          first={grid}
          units={project.units}
          onClose={(step) => {
            setAsking(false);
            if (step !== undefined) chooseGrid(board.id, step);
          }}
        />
      )}
    </>
  );
}

interface GridDialogProps {
  first: number;
  units: OpenBoard["project"]["units"];
  onClose(step?: number): void;
}

function GridDialog({ first, units, onClose }: GridDialogProps) {
  const [step, setStep] = useState<number | undefined>(first);
  const isPossible = step !== undefined && step >= SMALLEST_GRID && step <= LARGEST_GRID;
  const range = `From ${SMALLEST_GRID} to ${LARGEST_GRID} mm.`;
  return (
    <Dialog
      title="Grid"
      onCancel={() => onClose()}
      actions={
        <>
          <Button onClick={() => onClose()}>Cancel</Button>
          <Button variant="primary" disabled={!isPossible} onClick={() => onClose(step)}>
            Use this grid
          </Button>
        </>
      }
    >
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (isPossible) onClose(step);
        }}
      >
        <LengthInput
          label="Distance"
          units={units}
          value={step}
          onChange={setStep}
          error={step !== undefined && !isPossible ? range : undefined}
        />
      </form>
    </Dialog>
  );
}
