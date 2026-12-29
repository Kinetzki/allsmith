import type { Part, PartState } from "../../shared/contract";
import { commonTo } from "../../shared/model/commonTo";
import { useSession } from "../../shared/state/session";
import { Button, Checkbox, Dialog, ErrorNote } from "../../shared/ui";
import { namesInWords } from "../../shared/units/count";
import { writeStlFiles } from "../exchange";
import { choosePartsForStl } from "../partsForStl";
import { closeQuestion, type Question } from "../shell";
import { useTicks } from "./useTicks";

/** An agent can go on working while the list is open, so the list follows the project. */
export function StlPartsDialog({ question }: { question: Question }) {
  const snapshot = useSession((state) => state.snapshot);
  const { ticks, tick, goOn, busy, failure } = useTicks(question);

  const parts = snapshot?.project.parts ?? [];
  const withBody = parts.filter(({ id }) => hasBody(snapshot?.parts[id]));
  const isTicked = (part: Part) => ticks.get(part.id) ?? isTickedInProject(part);
  const ticked = withBody.filter(isTicked);
  const change = (of: Part[], next: boolean) => tick(of.map((part) => [part.id, isTickedInProject(part)]), next);
  const goAhead = () => goOn(choosePartsForStl, () => writeStlFiles(ticked.map(({ id }) => id)));

  return (
    <Dialog
      title="Which parts do you want as STL files?"
      width="medium"
      onCancel={closeQuestion}
      actions={
        <>
          <Button onClick={closeQuestion}>Cancel</Button>
          <Button variant="primary" data-autofocus disabled={busy || ticked.length === 0} onClick={goAhead}>
            Export…
          </Button>
        </>
      }
    >
      <p>The project remembers your choice.</p>
      <ul className="ap-ticks">
        <li className="ap-ticks-all">
          <Checkbox
            label="All parts"
            value={ticked.length > 0 && commonTo(withBody.map(isTicked))}
            disabled={busy || withBody.length === 0}
            onChange={(next) => change(withBody, next)}
          />
        </li>
        {parts.map((part) => (
          <li key={part.id}>
            <Checkbox
              label={<Name part={part} state={snapshot?.parts[part.id]} />}
              value={ticked.includes(part)}
              disabled={busy || !withBody.includes(part)}
              onChange={(next) => change([part], next)}
            />
          </li>
        ))}
      </ul>
      <p aria-live="polite">
        {ticked.length > 0 ? `${ticked.length} of ${parts.length} parts, one file each.` : "No part is ticked."}
      </p>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </Dialog>
  );
}

const isTickedInProject = ({ left_out_of_export }: Part): boolean => !left_out_of_export;

const hasBody = (state: PartState | undefined): boolean => state !== undefined && state.bodies.length > 0;

/** Also says why a part gets no file, or what is missing in it. */
function Name({ part, state }: { part: Part; state: PartState | undefined }) {
  const failed = part.features.filter(({ id }) => state?.features[id]?.type === "failed").map(({ name }) => name);
  return (
    <>
      <span>{part.name}</span>
      {!hasBody(state) && <span className="ap-remark"> no body yet</span>}
      {hasBody(state) && failed.length > 0 && (
        <span className="ap-remark ap-remark-failed"> without {namesInWords(failed)}, which failed</span>
      )}
    </>
  );
}
