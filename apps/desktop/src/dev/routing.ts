import { emit } from "@tauri-apps/api/event";

import { unplacedOn } from "../features/board/model/components";
import type { Actor, BoardId, JobId, Project, RoutingReport, Track, Via } from "../shared/contract";
import { newId } from "../shared/model/ids";
import { isRouting } from "../shared/model/routing";
import type { FakeSession } from "./fakeSession";
import { find } from "./lists";
import { refusal } from "./refusal";

type Done = Extract<RoutingReport, { state: "done" }>;

/** Works in rounds like the router and tells of each, but its tracks are only short pieces along the lower edge. */
export class FakeRouter {
  /** How many connections are open at the start and after each round. The job ends by itself after the last one. */
  open = [28, 17, 9, 5, 3];
  result: Pick<Done, "tracks" | "vias" | "left_out" | "failure"> = { tracks: 42, vias: 6, left_out: 5, failure: null };
  /** How many milliseconds a round takes, or `null` to wait for `finishRound`. */
  roundTime: number | null = null;
  /** The latest job, also when it is over. */
  report: RoutingReport | null = null;

  constructor(private readonly session: FakeSession) {}

  /** As in the app, nobody but the one who starts it hears of the beginning. */
  start(actor: Actor, board: BoardId): RoutingReport {
    if (isRouting(this.report)) {
      throw refusal("ROUTER_BUSY", "the router is already working in this project", { job: this.report.job });
    }
    const { project } = this.session;
    const routed = find(project.boards, board);
    if (routed.outline.type === "none") throw refusal("NO_OUTLINE", "the board has no outline: nothing is drawn yet");
    const unplaced = unplacedOn(project, routed).map(({ reference }) => reference);
    const [open = 0] = this.open;
    if (open === 0) {
      const message = "there is nothing to route: no connection is open between components that have a place";
      throw refusal("NOTHING_TO_ROUTE", message, { unplaced });
    }
    const job = newId();
    this.report = { job, board, actor, rounds: 0, open_connections: open, unplaced, state: "running" };
    this.session.reserved = board;
    this.goOn(job);
    return this.report;
  }

  /** Ends the job with what the finished rounds have brought. */
  stop(): RoutingReport | null {
    if (isRouting(this.report)) this.end(this.report);
    return this.report;
  }

  /** Ends the job without a trace, as when its project is closed. */
  giveUp(): void {
    this.report = null;
    this.session.reserved = null;
  }

  finishRound(): void {
    if (!isRouting(this.report)) throw new Error("The router does not work on anything.");
    const rounds = this.report.rounds + 1;
    this.tell({ ...this.report, rounds, open_connections: this.open[rounds] ?? 0 });
    if (rounds >= this.open.length - 1) this.end(this.report);
    else this.goOn(this.report.job);
  }

  /** The app sends each report on its own, so that a test can as well. */
  tell(report: RoutingReport): void {
    this.report = report;
    void emit("routing", report);
  }

  private goOn(job: JobId): void {
    if (this.roundTime === null) return;
    setTimeout(() => isRouting(this.report) && this.report.job === job && this.finishRound(), this.roundTime);
  }

  private end(report: RoutingReport): void {
    this.session.reserved = null;
    if (report.rounds === 0) return this.tell({ ...report, state: "unchanged" });
    this.tell({ ...report, state: "applying" });
    const { tracks, vias } = this.result;
    const edits = [{ type: "lay", tracks: pieces(tracks), vias: holes(this.session.project, report.board, vias) } as const];
    const { revision } = this.session.change(report.actor, [{ type: "edit_board", board: report.board, edits }], "Route board");
    this.tell({ ...report, ...this.result, state: "done", revision });
  }
}

const pieces = (amount: number): Track[] =>
  Array.from({ length: amount }, (_, index) => ({
    id: newId(),
    net: null,
    layer: "F.Cu",
    width: 0.25,
    from: [1 + index / 2, 1],
    to: [1.4 + index / 2, 1],
  }));

const holes = (project: Project, board: BoardId, amount: number): Via[] => {
  const { via_diameter: diameter, via_hole: hole } = find(project.boards, board).rules.default;
  return Array.from({ length: amount }, (_, index) => ({
    id: newId(),
    net: null,
    at: [1 + index, 2],
    diameter,
    hole,
    from: "F.Cu",
    to: "B.Cu",
  }));
};
