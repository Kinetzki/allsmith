import type { Board, BoardId, CheckedItem, FeatureId, NetName, PartId, RoutingReport } from "../contract";
import { backend } from "../ipc/backend";
import { type Failure, toFailure } from "../ipc/failure";
import { isRouting } from "../model/routing";
import { inTurn, onRefused, session, useProject } from "./session";
import { createStore, useStore } from "./store";

interface RoutingState {
  /** The latest job of the open project, also when it is over. */
  report: RoutingReport | null;
  /** When the job began. Nothing when this window learned of it only later. */
  startedAt: number | null;
  /** How many connections were open then. Nothing when the window learned of it after the first round. */
  openAtStart: number | null;
  /** Whether the window has seen the job at work. What became of any other is old news. */
  isWitnessed: boolean;
  isStopping: boolean;
}

const NOTHING: RoutingState = { report: null, startedAt: null, openAtStart: null, isWitnessed: false, isStopping: false };

export const routing = createStore(NOTHING);
export const useRouting = <S>(select: (state: RoutingState) => S): S => useStore(routing, select);

/** The app tells of a job after each round. What comes late must not take the place of newer news. */
export function hearOfRouting(report: RoutingReport): void {
  const known = routing.get();
  if (known.report?.job !== report.job) {
    const openAtStart = report.rounds === 0 && isRouting(report) ? report.open_connections : null;
    routing.set({ ...NOTHING, report, openAtStart, isWitnessed: isRouting(report) });
  } else if (progressOf(report) >= progressOf(known.report)) routing.set({ report });
}

/** Rises from one report of a job to the next. */
function progressOf(report: RoutingReport): number {
  if (!isRouting(report)) return Infinity;
  return report.rounds + (report.state === "applying" ? 0.5 : 0);
}

/** Comes after the changes that are still on their way, because the board is locked from then on. */
export const startRouting = (board: BoardId, nets: NetName[] | null) =>
  inTurn(async () => {
    try {
      hearOfRouting(await backend.routing.start(board, nets));
      routing.set({ startedAt: Date.now() });
    } catch (cause) {
      const failure = toFailure(cause);
      noticeJob(failure);
      throw failure;
    }
  });

/** Ends the job, whoever started it. Resolves when what was routed until then is on the board. */
export async function stopRouting(): Promise<void> {
  routing.set({ isStopping: true });
  try {
    const report = await backend.routing.stop();
    if (report) hearOfRouting(report);
  } finally {
    routing.set({ isStopping: false });
  }
}

/** The user has read what became of a job. */
export const dismissRouting = () => routing.set(NOTHING);

/** Asks for the latest job, because the app does not tell of its beginning. */
async function lookForJob(): Promise<void> {
  const { report: before } = routing.get();
  try {
    const report = await backend.routing.report();
    if (report && routing.get().report === before && session.get().project) hearOfRouting(report);
  } catch (cause) {
    console.error("The state of the router could not be read.", cause);
  }
}

/** A refusal can be the first sign of a job that an agent has started. */
function noticeJob({ code }: Failure): void {
  if (code === "BOARD_BUSY" || code === "ROUTER_BUSY") void lookForJob();
}

onRefused(noticeJob);

let seen = session.get().epoch;
session.subscribe(() => {
  const { project, epoch } = session.get();
  if (!project && routing.get().report) routing.set(NOTHING);
  if (epoch === seen) return;
  seen = epoch;
  routing.set(NOTHING);
  if (project) void lookForJob();
});

/** What the router keeps from being changed while it works. */
type Lockable = CheckedItem | { type: "sketch"; part: PartId; feature: FeatureId };

/** The board that the router works on, when that keeps this item from being changed (D45, A145). */
export function useRoutedBoard(item: Lockable | undefined): Board | undefined {
  const busy = useRouting(({ report }) => (isRouting(report) ? report.board : undefined));
  const board = useProject()?.boards.find(({ id }) => id === busy);
  return board && item && isLockedWith(board, item) ? board : undefined;
}

function isLockedWith({ id, circuit, outline }: Board, item: Lockable): boolean {
  switch (item.type) {
    case "board":
      return item.id === id;
    case "circuit":
      return item.id === circuit;
    case "sketch":
      return outline.type === "sketch" && outline.part === item.part && outline.sketch === item.feature;
  }
}
