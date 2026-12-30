import type { Part, PartState } from "../../shared/contract";
import { useSession } from "../../shared/state/session";
import { Checkbox } from "../../shared/ui";
import { namesInWords } from "../../shared/units/count";
import { writePrintingFile, writeStlFiles } from "../exchange";
import type { Question } from "../shell";
import { ExportListDialog } from "./ExportListDialog";

export function PartsDialog({ question: { format } }: { question: Extract<Question, { type: "parts_to_export" }> }) {
  const snapshot = useSession((state) => state.snapshot);
  const stateOf = ({ id }: Part) => snapshot?.parts[id];
  const isOneFile = format === "3mf";
  return (
    <ExportListDialog
      title={isOneFile ? "Which parts do you want in the 3MF file?" : "Which parts do you want as STL files?"}
      type="part"
      items={snapshot?.project.parts ?? []}
      canExport={(part) => hasBody(stateOf(part))}
      written={isOneFile ? "in one file" : "one file each"}
      line={(part, tick) => <Checkbox label={<Name part={part} state={stateOf(part)} />} {...tick} />}
      onExport={isOneFile ? writePrintingFile : writeStlFiles}
    />
  );
}

const hasBody = (state: PartState | undefined): boolean => state !== undefined && state.bodies.length > 0;

/** Also says why a part gets no file, or what is missing in it. */
function Name({ part, state }: { part: Part; state: PartState | undefined }) {
  const failed = part.features.filter(({ id }) => state?.features[id]?.type === "failed").map(({ name }) => name);
  const off = part.features.filter((step) => step.off).map(({ name }) => name);
  return (
    <>
      <span>{part.name}</span> {!hasBody(state) && <span className="ap-remark">no body yet</span>}
      {hasBody(state) && failed.length > 0 && (
        <span className="ap-remark ap-remark-failed">without {namesInWords(failed)}, which failed</span>
      )}
      {hasBody(state) && off.length > 0 && (
        <span className="ap-remark">
          without {namesInWords(off)}, which {off.length === 1 ? "is" : "are"} switched off
        </span>
      )}
    </>
  );
}
