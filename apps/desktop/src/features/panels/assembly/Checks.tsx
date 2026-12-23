import { type ReactNode, useCallback, useEffect, useState } from "react";

import type { Assembly, BomRow, Interference, Project } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { type Failure, toFailure } from "../../../shared/ipc/failure";
import { instanceName } from "../../../shared/model/lookup";
import { useSession } from "../../../shared/state/session";
import { endTask } from "../../../shared/state/workspace";
import { formatVolume } from "../../../shared/units/length";
import { Button, ErrorNote, IconButton, Section } from "../../../shared/ui";

type Answer<T> = { type: "asking" } | { type: "answered"; value: T; revision: number } | { type: "failed"; failure: Failure };

/** Asks once when opened and again on request. An answer to an older model is marked. */
function useCheck<T>(ask: () => Promise<T>) {
  const revision = useSession((state) => state.snapshot?.revision ?? 0);
  const [answer, setAnswer] = useState<Answer<T>>({ type: "asking" });
  const check = useCallback(async () => {
    setAnswer({ type: "asking" });
    try {
      const value = await ask();
      setAnswer({ type: "answered", value, revision });
    } catch (cause) {
      setAnswer({ type: "failed", failure: toFailure(cause) });
    }
  }, [ask, revision]);
  useEffect(() => {
    void check();
    // Only opening the panel asks by itself, because a check can take long on a large assembly.
  }, [ask]);
  return { answer, check, isOutdated: answer.type === "answered" && answer.revision !== revision };
}

interface CheckPanelProps<T> {
  title: string;
  /** While it is asking, on the button that asks again, and once the model has changed. */
  texts: { asking: string; again: string; outdated: string };
  ask(): Promise<T>;
  children(value: T): ReactNode;
}

function CheckPanel<T>({ title, texts, ask, children }: CheckPanelProps<T>) {
  const { answer, check, isOutdated } = useCheck(ask);
  return (
    <Section title={title} actions={<IconButton icon="close" label={`Close ${title.toLowerCase()}`} onClick={endTask} />}>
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

const INTERFERENCE_TEXTS = {
  asking: "Checking…",
  again: "Check again",
  outdated: "The assembly has changed since this was checked.",
};

export function InterferencePanel({ project, assembly }: { project: Project; assembly: Assembly }) {
  const { id } = assembly;
  const ask = useCallback(() => backend.query.interference(id), [id]);
  return (
    <CheckPanel<Interference[]> title="Interference" texts={INTERFERENCE_TEXTS} ask={ask}>
      {(overlaps) =>
        overlaps.length === 0 ? (
          <p className="ui-empty">No parts overlap.</p>
        ) : (
          <table className="ui-table">
            <thead>
              <tr>
                <th>Parts</th>
                <th className="ui-number">Overlap</th>
              </tr>
            </thead>
            <tbody>
              {overlaps.map(({ a, b, volume }) => (
                <tr key={`${a}/${b}`}>
                  <td>
                    {instanceName(project, assembly, a)} and {instanceName(project, assembly, b)}
                  </td>
                  <td className="ui-number">{formatVolume(volume, project.units)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )
      }
    </CheckPanel>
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
                <th>Part</th>
                <th className="ui-number">Quantity</th>
              </tr>
            </thead>
            <tbody>
              {rows.map(({ part, name, quantity }) => (
                <tr key={part}>
                  <td>{name}</td>
                  <td className="ui-number">{quantity}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )
      }
    </CheckPanel>
  );
}
