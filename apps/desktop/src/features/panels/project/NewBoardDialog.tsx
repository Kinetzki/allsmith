import { useState } from "react";

import type { BoardOutline, Project } from "../../../shared/contract";
import { rectangularEdge, whyNoSide } from "../../../shared/model/boardEdge";
import { emptyBoard } from "../../../shared/model/emptyBoard";
import { apply } from "../../../shared/state/session";
import { openDocument } from "../../../shared/state/workspace";
import { Button, Checkbox, Dialog, ErrorNote, LengthInput, Select, useAction } from "../../../shared/ui";
import { circuitsWithoutBoard } from "./newBoard";

const LAYERS = [
  { value: "2", label: "2" },
  { value: "4", label: "4" },
];

/** In millimetres. Most makers offer boards up to this size for little money. */
const FIRST_SIZE = 100;

/** Asks what the board of a circuit is like at first. All of it can be changed later. */
export function NewBoardDialog({ project, onClose }: { project: Project; onClose(): void }) {
  const circuits = circuitsWithoutBoard(project);
  const [chosen, setChosen] = useState(circuits[0]?.id ?? "");
  const [layers, setLayers] = useState("2");
  const [hasEdge, setEdge] = useState(true);
  const [width, setWidth] = useState<number | undefined>(FIRST_SIZE);
  const [height, setHeight] = useState<number | undefined>(FIRST_SIZE);
  const { busy, failure, run } = useAction();

  const circuit = circuits.find(({ id }) => id === chosen);
  const errors = { width: whyNoSide(width), height: whyNoSide(height) };
  const outline = hasEdge ? outlineOf(errors.width ? undefined : width, errors.height ? undefined : height) : NO_EDGE;
  const { units } = project;

  const make = () =>
    run(async () => {
      if (!circuit || !outline) return;
      const board = emptyBoard({ name: circuit.name, circuit: circuit.id, copper_layers: Number(layers), outline });
      await apply([{ type: "add_board", board }], "Add board");
      onClose();
      openDocument({ type: "board", id: board.id });
    });

  return (
    <Dialog
      title="New board"
      onCancel={onClose}
      actions={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" data-autofocus disabled={busy || !circuit || !outline} onClick={() => void make()}>
            Make the board
          </Button>
        </>
      }
    >
      {circuits.length > 1 && (
        <Select
          label="Circuit"
          value={chosen}
          options={circuits.map(({ id, name }) => ({ value: id, label: name }))}
          onChange={setChosen}
        />
      )}
      <Select label="Copper layers" value={layers} options={LAYERS} onChange={setLayers} />
      <Checkbox label="Give it a rectangular edge" value={hasEdge} onChange={setEdge} />
      {hasEdge && (
        <>
          <LengthInput label="Width" units={units} value={width} error={errors.width} onChange={setWidth} />
          <LengthInput label="Height" units={units} value={height} error={errors.height} onChange={setHeight} />
        </>
      )}
      <p>All components of the circuit lie beside the board at first.</p>
      {!circuit && <ErrorNote>Every circuit has a board by now.</ErrorNote>}
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </Dialog>
  );
}

const NO_EDGE: BoardOutline = { type: "none" };

const outlineOf = (width: number | undefined, height: number | undefined): BoardOutline | undefined =>
  width === undefined || height === undefined ? undefined : { type: "own", shapes: rectangularEdge(width, height) };
