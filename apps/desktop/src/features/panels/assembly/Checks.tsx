import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";

import type { Assembly, BomRow } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { type Failure, toFailure } from "../../../shared/ipc/failure";
import { memberId } from "../../../shared/model/members";
import { useSession } from "../../../shared/state/session";
import { endTask } from "../../../shared/state/workspace";
import { Button, ErrorNote, IconButton, Section } from "../../../shared/ui";

type Answer<T> = { type: "asking" } | { type: "answered"; value: T; revision: number } | { type: "failed"; failure: Failure };

/** Asks once for each `ask`, and again on request. An answer to an older model is marked. */
function useCheck<T>(ask: () => Promise<T>) {
  const revision = useSession((state) => state.snapshot?.revision ?? 0);
  const [answer, setAnswer] = useState<Answer<T>>({ type: "asking" });
  const asked = useRef(0);
  const check = useCallback(async () => {
    const turn = ++asked.current;
    const show = (next: Answer<T>) => turn === asked.current && setAnswer(next);
    setAnswer({ type: "asking" });
    try {
      const value = await ask();
      show({ type: "answered", value, revision });
    } catch (cause) {
      show({ type: "failed", failure: toFailure(cause) });
    }
  }, [ask, revision]);
  useEffect(() => {
    void check();
    // A change of the model does not ask by itself, because a check can take long on a large assembly.
  }, [ask]);
  return { answer, check, isOutdated: answer.type === "answered" && answer.revision !== revision };
}

interface CheckPanelProps<T> {
  title: string;
  /** While it is asking, on the button that asks again, and once the model has changed. */
  texts: { asking: string; again: string; outdated: string };
  /** What the check depends on, above its answer. */
  setting?: ReactNode;
  ask(): Promise<T>;
  children(value: T): ReactNode;
}

export function CheckPanel<T>({ title, texts, setting, ask, children }: CheckPanelProps<T>) {
  const { answer, check, isOutdated } = useCheck(ask);
  return (
    <Section title={title} actions={<IconButton icon="close" label={`Close ${title.toLowerCase()}`} onClick={endTask} />}>
      {setting && <div className="pn-form">{setting}</div>}
      <div aria-live="polite">
        {answer.type === "asking" && <p className="ui-empty">{texts.asking}</p>}
        {answer.type === "answered" && children(answer.value)}
        {isOutdated && <p className="ui-empty">{texts.outdated}</p>}
      </div>
      {answer.type === "failed" && <ErrorNote>{answer.failure.message}</ErrorNote>}
      <div className="pn-form">
        <div className="pn-buttons">
          <Button onClick={() => void check()} disabled={answer.type === "asking"}>
            {texts.again}
          </Button>
        </div>
      </div>
    </Section>
  );
}

const LIST_TEXTS = {
  asking: "Counting…",
  again: "Update list",
  outdated: "The assembly has changed since this list was made.",
};

export function BillOfMaterialsPanel({ assembly: { id } }: { assembly: Assembly }) {
  const ask = useCallback(() => backend.query.billOfMaterials(id), [id]);
  return (
    <CheckPanel<BomRow[]> title="Bill of materials" texts={LIST_TEXTS} ask={ask}>
      {(rows) =>
        rows.length === 0 ? (
          <p className="ui-empty">The assembly is empty.</p>
        ) : (
          <table className="ui-table">
            <thead>
              <tr>
                <th className="ui-number">No.</th>
                <th>Part</th>
                <th className="ui-number">Quantity</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={memberId(row)}>
                  <td className="ui-number">{row.number}</td>
                  <td>{row.name}</td>
                  <td className="ui-number">{row.quantity}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )
      }
    </CheckPanel>
  );
}
