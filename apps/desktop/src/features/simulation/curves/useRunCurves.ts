import { useMemo, useState } from "react";

import type { Curve, JobId, Recorded, ShownCurves } from "../../../shared/contract";
import type { Failure } from "../../../shared/ipc/failure";
import { type Reply, useReply, useReplyInTurn } from "../../../shared/state/useReply";
import { keyOf, type Line, linesOf, type Picked, withoutColor } from "./lines";
import { type Axis, covers, lengthIn, type Range, widened } from "./range";
import type { ShownRun } from "./runs";

export type AskCurves = (job: JobId, of: Recorded[], part: Range | null, points: number) => Promise<ShownCurves>;

/** Something that has curves, and how far they go. */
export interface Course {
  job: JobId;
  axis: Axis;
  whole: Range;
}

/** What a simulation has recorded: values of everything at rest, or curves over time or frequency. */
export type Recording = { axis: null; values: Curve[] } | Course;

/** Enough to learn what was recorded and how far it goes. */
const FEW_POINTS = 4;

export const useRecording = (ask: AskCurves, job: JobId | undefined): Reply<Recording> | undefined =>
  useReply<Recording>(job, async (job) => {
    const { axis, curves } = await ask(job, [], null, FEW_POINTS);
    return axis === null ? { axis, values: curves } : { job, axis, whole: rangeOf(axis, curves) };
  });

/** From the first point of all curves to the last. Time begins at 0, also when the first point comes a little later. */
function rangeOf(axis: Axis, curves: Curve[]): Range {
  const places = curves.flatMap((curve) => ("points" in curve ? curve.points.map(([place]) => place) : []));
  return [axis === "s" ? 0 : Math.min(...places), Math.max(...places)];
}

/** The app gives no more for each curve. */
const MOST_POINTS = 5000;
/** So that not every small change of the window asks for other curves. */
const POINTS_AT_ONCE = 500;

/** Of all curves in one answer. With more, a picture would no longer follow the mouse. */
const MOST_TOGETHER = 60_000;
/** Where there are so many curves, nobody can see more of a single one. */
const FEWEST_POINTS = 200;

/** Two for each pixel, because every stretch of a curve comes with its lowest and highest point. */
export function pointsFor(pixels: number, curves: number): number {
  const wanted = Math.min(Math.ceil((2 * pixels) / POINTS_AT_ONCE) * POINTS_AT_ONCE, MOST_POINTS);
  return Math.max(Math.min(wanted, Math.floor(MOST_TOGETHER / curves)), FEWEST_POINTS);
}

interface Question {
  job: JobId;
  of: Recorded[];
  part: Range | null;
  points: number;
  /** Those of this simulation. The app does not need them, but the curves in its reply do. */
  runs: ShownRun[];
}

export interface Drawn {
  /** The finest that are there for this part. */
  linesIn(view: Range): Line[];
  /** Those of the simulation that the lines come from. */
  runs: ShownRun[];
  /** Why something that is picked has no curve, by its key. */
  missing: Map<string, string>;
  failure: Failure | undefined;
}

/**
 * The curves of one simulation, in as many points as the picture can show. When only a part of them is seen, finer
 * ones are asked for, and until these are there the coarse ones stand in.
 */
export function useDrawn(
  ask: AskCurves,
  course: Course | undefined,
  /** Empty when there is only one. */
  runs: ShownRun[],
  picked: Picked[],
  /** Null for everything. */
  view: Range | null,
  /** How many pixels there are for it. */
  width: number,
): Drawn {
  const part = usePart(course, view);
  const of = useMemo(() => picked.map(withoutColor), [picked]);
  const isWanted = of.length > 0 && width > 0;
  const curves = of.length * Math.max(runs.length, 1);
  const load = ({ job, of, part, points }: Question) => ask(job, of, part, points);
  const all = useReplyInTurn<ShownCurves, Question>(
    course && isWanted ? { job: course.job, of, part: null, points: pointsFor(width, curves), runs } : undefined,
    load,
  );
  const detail = useReplyInTurn<ShownCurves, Question>(
    course && isWanted && part ? { job: course.job, of, part, points: pointsFor(2 * width, curves), runs } : undefined,
    load,
  );
  return useMemo(() => {
    const fine = detail?.question.job === all?.question.job ? detail : undefined;
    const linesIn = (reply: Reply<ShownCurves, Question> | undefined, of: Picked) =>
      linesOf(of, reply?.value?.curves ?? [], reply?.question.runs ?? []);
    const finestIn = (view: Range): Line[] => {
      const isSeen = course && fine?.question.part && covers(fine.question.part, view, course.whole);
      return picked.flatMap((of) => {
        const lines = isSeen ? linesIn(fine, of) : [];
        return lines.length > 0 ? lines : linesIn(all, of);
      });
    };
    return {
      linesIn: finestIn,
      runs: all?.question.runs ?? [],
      missing: reasonsIn(all?.value),
      failure: all?.failure ?? fine?.failure,
    };
  }, [course, picked, all, detail]);
}

/** Why these have no value at rest, by their keys. Of the others, every value is there already. */
export function useReasons(ask: AskCurves, job: JobId, absent: Picked[]): Map<string, string> {
  const of = absent.map(withoutColor);
  const question = of.length > 0 ? JSON.stringify([job, of]) : undefined;
  return reasonsIn(useReply(question, () => ask(job, of, null, FEW_POINTS))?.value);
}

const reasonsIn = (shown: ShownCurves | undefined) => new Map(shown?.missing.map((of) => [keyOf(of), of.reason]));

/** Finer curves are asked for when those that are there go over so many times as much as is seen. */
const TOO_MUCH = 3;

/** What to ask for, so that there are fine curves in this view. The part that is there, as long as it will do. */
export function partFor({ axis, whole }: Course, view: Range, part: Range | null): Range {
  const isEnough = part && covers(part, view, whole) && lengthIn(axis, part, view) < TOO_MUCH;
  return isEnough ? part : widened(axis, view, whole);
}

function usePart(course: Course | undefined, view: Range | null): Range | null {
  const [part, setPart] = useState<Range | null>(null);
  const next = course && view ? partFor(course, view, part) : null;
  // By their numbers, because a run that is much longer than the view has no part that is short enough.
  if (part?.[0] === next?.[0] && part?.[1] === next?.[1]) return part;
  setPart(next);
  return next;
}
