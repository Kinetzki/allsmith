import type { RoutingReport } from "../contract";
import { sentence } from "../ipc/failure";
import { countsInWords, namesInWords } from "../units/count";

type RoutingAtWork = Extract<RoutingReport, { state: "running" | "applying" }>;

/** Whether the router still works on a board, or its result is on the way there. */
export const isRouting = (report: RoutingReport | null): report is RoutingAtWork =>
  report?.state === "running" || report?.state === "applying";

export const connectionsInWords = (amount: number): string => (amount === 1 ? "1 connection" : `${amount} connections`);

/** What has become of a job that is over, one sentence for each thing to know. */
export function resultInWords(report: RoutingReport): string[] {
  switch (report.state) {
    case "running":
    case "applying":
      return [];
    case "unchanged":
      return ["The router was stopped before its first round was over. The board is as it was."];
    case "failed":
      return ["The router has failed. The board is as it was.", sentence(report.error.message)];
    case "done": {
      const { left_out, failure } = report;
      return [
        addedInWords(report),
        ...(left_out > 0 ? [leftOutInWords(left_out)] : []),
        ...(failure ? [`The router ended early. ${sentence(failure.message)}`] : []),
      ];
    }
  }
}

function addedInWords({ tracks, vias, open_connections: open }: Extract<RoutingReport, { state: "done" }>): string {
  const isOpen = `${connectionsInWords(open)} ${open === 1 ? "is" : "are"} still open`;
  const added = [countsInWords([[tracks, "track"]]), countsInWords([[vias, "via"]])].filter(Boolean);
  if (added.length === 0) return `The router has found no way. ${isOpen}.`;
  return `${namesInWords(added)} added, ${open > 0 ? isOpen : "no connection is left open"}.`;
}

const leftOutInWords = (amount: number): string =>
  amount === 1
    ? "1 piece was left out because it would have broken a rule."
    : `${amount} pieces were left out because they would have broken a rule.`;
