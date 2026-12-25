import type { RoutingReport } from "../shared/contract";
import { isRouting, resultInWords } from "../shared/model/routing";
import { hearOfRouting } from "../shared/state/routing";
import { session } from "../shared/state/session";
import { isOpenDocument } from "../shared/state/workspace";
import { inform, warn } from "./shell";

/** The end of a job is told over its board. When the user looks at something else, it is told in the window. */
export function takeRouterNews(report: RoutingReport): void {
  hearOfRouting(report);
  if (isRouting(report) || isOpenDocument(report.board)) return;
  const board = session.get().snapshot?.project.boards.find(({ id }) => id === report.board);
  if (!board) return;
  const tell = report.state === "failed" ? warn : inform;
  tell(`${board.name}: ${resultInWords(report).join(" ")}`);
}
