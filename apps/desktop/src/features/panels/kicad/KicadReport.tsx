import type { Difference, OpenedKicad } from "../../../shared/contract";
import { Button, Dialog } from "../../../shared/ui";
import { LeftOutTable, UNKNOWN_HERE } from "./LeftOutTable";

export type KicadRemarks = Pick<OpenedKicad, "left_out" | "differences">;

interface KicadReportProps {
  remarks: KicadRemarks;
  onClose(): void;
}

/** What an opened project of KiCad lost on the way, and where its two halves contradicted each other. */
export function KicadReport({ remarks, onClose }: KicadReportProps) {
  const { left_out, differences } = remarks;
  return (
    <Dialog
      title="The KiCad project is open, with these remarks"
      onCancel={onClose}
      actions={
        <Button variant="primary" data-autofocus onClick={onClose}>
          Close
        </Button>
      }
    >
      {left_out.length > 0 && <LeftOutTable title="Left out" note={UNKNOWN_HERE} leftOut={left_out} />}
      {differences.length > 0 && <DifferenceTable differences={differences} />}
    </Dialog>
  );
}

function DifferenceTable({ differences }: { differences: Difference[] }) {
  return (
    <section className="pn-report">
      <h3>Schematic and board differ</h3>
      <p>Footprints are now those of the board. Everything else follows the schematic.</p>
      <div className="pn-report-table">
        <table className="ui-table" aria-label="Differences">
          <thead>
            <tr>
              <th>Where</th>
              <th>Schematic</th>
              <th>Board</th>
            </tr>
          </thead>
          <tbody>
            {differences.map((difference, index) => {
              const [where, circuit, board] = cells(difference);
              return (
                <tr key={index}>
                  <td>{where}</td>
                  <td>{circuit}</td>
                  <td>{board}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </section>
  );
}

/** Where they differ, what the schematic says and what the board says. */
function cells(difference: Difference): [where: string, circuit: string, board: string] {
  const { reference } = difference;
  switch (difference.type) {
    case "property":
      return [`${reference}, ${difference.property}`, difference.circuit || "none", difference.board || "none"];
    case "net":
      return [
        `${reference}, pad ${difference.pad}`,
        difference.circuit ?? "not connected",
        difference.board ?? "not connected",
      ];
    case "only_in_circuit":
      return [reference, "there", "missing, now beside the board"];
    case "only_on_board":
      return [reference, "missing", "there"];
    case "no_footprint":
      return [`${reference}, footprint`, difference.footprint, "missing, and not in the library"];
  }
}
