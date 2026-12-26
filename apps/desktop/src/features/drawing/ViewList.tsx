import type { Drawing, ViewId } from "../../shared/contract";
import { Icon } from "../../shared/icons/Icon";
import { sentence } from "../../shared/ipc/failure";
import { Section } from "../../shared/ui";
import { chooseTool, selectItem, useEditor } from "./editor";
import { useSheet } from "./useSheet";

function open(id: ViewId): void {
  chooseTool({ type: "select" });
  selectItem({ type: "view", id });
}

/** The views on a sheet, to find one of them and its settings. */
export function ViewList({ drawing }: { drawing: Drawing }) {
  const sheet = useSheet(drawing.id);
  const selected = useEditor((state) => state.selected);
  return (
    <Section title={`Views (${drawing.views.length})`}>
      {drawing.views.length === 0 && <p className="ui-empty">There are no views yet.</p>}
      <ul className="dw-views">
        {drawing.views.map(({ id, name, kind }) => {
          const outcome = sheet?.views.find((shown) => shown.id === id)?.outcome;
          const problem = outcome?.type === "failed" ? sentence(outcome.reason) : undefined;
          return (
            <li key={id}>
              <button
                type="button"
                className={problem && "dw-view-failed"}
                title={problem}
                aria-current={selected?.type === "view" && selected.id === id}
                onClick={() => open(id)}
              >
                <Icon name={problem ? "error" : `${kind.type}_view`} />
                <span>{name}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </Section>
  );
}
