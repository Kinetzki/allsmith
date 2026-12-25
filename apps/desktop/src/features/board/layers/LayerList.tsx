import { type Board, layerColors, type Project } from "../../../shared/contract";
import { Checkbox, Section } from "../../../shared/ui";
import { bringToTop, showLayer, showOpenConnections, useLayers } from "./choice";
import { layerLabel, plainName } from "./names";

/** The layers of a board, to show, to hide and to bring to the top. */
export function LayerList({ project, board }: { project: Project; board: Board }) {
  const { layers, view } = useLayers(project, board);
  return (
    <Section title="Layers">
      <ul className="bd-layers">
        {layers.map((layer) => (
          <li key={layer}>
            <input
              type="checkbox"
              aria-label={`Show ${plainName(layer)}`}
              checked={view.layers.includes(layer)}
              onChange={(event) => showLayer(board.id, layer, event.currentTarget.checked)}
            />
            <span className="bd-color" style={{ background: layerColors[layer] }} />
            <button
              type="button"
              aria-pressed={view.top === layer}
              title="Bring to the top"
              onClick={() => bringToTop(board.id, layer)}
            >
              {layerLabel(layer)}
            </button>
          </li>
        ))}
      </ul>
      <div className="bd-connections">
        <Checkbox
          label="Open connections"
          value={view.open_connections}
          onChange={(isShown) => showOpenConnections(board.id, isShown)}
        />
      </div>
    </Section>
  );
}
