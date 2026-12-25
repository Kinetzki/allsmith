import type { LeftOut } from "../../../shared/contract";

/** For what comes from KiCad into the project. */
export const UNKNOWN_HERE = "allsmith does not know these. The files of KiCad are unchanged and still have them.";

interface LeftOutTableProps {
  title: string;
  /** What that means for the user. */
  note: string;
  leftOut: LeftOut[];
}

export function LeftOutTable({ title, note, leftOut }: LeftOutTableProps) {
  // In a file that was written, there is no line for what it lacks.
  const isWritten = leftOut.every(({ line }) => line === 0);
  return (
    <section className="pn-report">
      <h3>{title}</h3>
      <p>{note}</p>
      <div className="pn-report-table">
        <table className="ui-table" aria-label={title}>
          <thead>
            <tr>
              <th>What</th>
              <th className="ui-number">Times</th>
              <th>{isWritten ? "Missing in" : "First in"}</th>
            </tr>
          </thead>
          <tbody>
            {leftOut.map(({ file, what, count, line }) => (
              <tr key={`${file}/${what}`}>
                <td>{what}</td>
                <td className="ui-number">{count}</td>
                <td>{line === 0 ? file : `${file}, line ${line}`}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}
