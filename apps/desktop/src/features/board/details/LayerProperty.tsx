import { type Send, SelectProperty } from "../../../shared/ui";
import { layerLabel } from "../layers/names";
import { layersOf } from "../layers/stack";
import { EDGE } from "../model/edge";
import type { OpenBoard } from "../model/open";

interface LayerPropertyProps {
  open: OpenBoard;
  value: string;
  send: Send<string>;
}

/** The layer of a text or drawing. The edge of the board is changed in its setup. */
export function LayerProperty({ open: { project, board }, value, send }: LayerPropertyProps) {
  const layers = layersOf(project, board).filter((layer) => layer !== EDGE);
  return (
    <SelectProperty
      label="Layer"
      value={value}
      options={layers.map((layer) => ({ value: layer, label: layerLabel(layer) }))}
      send={send}
    />
  );
}
