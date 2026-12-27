import { type ReactNode, useMemo, useRef, useState } from "react";

import type { Curve, JobId, NetName, Recorded } from "../../../shared/contract";
import { Checkbox, ErrorNote } from "../../../shared/ui";
import { CurveChart, plotWidth } from "./CurveChart";
import { CurveTable, type Explain } from "./CurveTable";
import { keyOf, type Picked, withoutColor } from "./lines";
import { askOverValues } from "./overValues";
import { placeInWords } from "./place";
import { around, type Range, unitOf, within } from "./range";
import { RestTable } from "./RestTable";
import { AS_DRAWN, type ShownRun, type SweptValues } from "./runs";
import { RunTable } from "./RunTable";
import { type AskCurves, type Course, useDrawn, useReasons, useRecording } from "./useRunCurves";
import type { Several } from "./useSeveral";
import { useSize } from "./useSize";

/** What is seen of a simulation. */
export interface Seen {
  job: JobId;
  /** Those that have a curve. Empty at rest, where a table has everything. */
  of: Recorded[];
  /** What the user has zoomed to, also in words. */
  part?: { range: Range; from: string; to: string } | undefined;
}

interface CurvesProps {
  ask: AskCurves;
  /** The simulation whose curves are shown. */
  job: JobId;
  /** Its runs, when it has more than one. */
  several?: Several | undefined;
  /** The run before, as long as it is known. */
  before: JobId | undefined;
  picked: Picked[];
  /** Nets that nothing holds at a voltage. */
  held: NetName[];
  onTakeAway(of: Recorded): void;
  explain?: Explain;
  /** What can be done with that which is seen. */
  offer?: ((seen: Seen) => ReactNode) | undefined;
  /** What else came out of the simulation. It stands beside the curves. */
  children?: ReactNode;
}

/** What a simulation has recorded: lines over time, frequency or swept values, or a table at rest. */
export function Curves({ children, several, ...rest }: CurvesProps) {
  const { ask, job, before } = rest;
  const [isBeforeShown, setBeforeShown] = useState(true);
  const latest = useRecording(ask, job);
  const earlier = useRecording(ask, isBeforeShown ? before : undefined);
  const run = latest?.value;
  const old = isBeforeShown && before !== undefined ? earlier : undefined;
  // The curves of a new simulation come a little later than its runs. Until then, both are of the one before.
  const [shown, setShown] = useState({ job, several });
  if (latest?.question === job && (shown.job !== job || shown.several !== several)) setShown({ job, several });
  const { several: runs } = shown;
  const side = (
    <>
      {before !== undefined && (
        <div className="sm-choice">
          <Checkbox label="Show the run before" value={isBeforeShown} onChange={setBeforeShown} />
          {old?.failure && <p className="sm-reason">Its curves are not there. {old.failure.message}</p>}
        </div>
      )}
      {children}
    </>
  );
  if (run?.axis) {
    const sameAxis = old?.value?.axis === run.axis ? old.value : undefined;
    return (
      <Plotted key={String(run.axis)} {...rest} course={run} several={runs} before={sameAxis}>
        {side}
      </Plotted>
    );
  }
  if (run && runs?.swept) {
    const { swept, name } = runs;
    // What is seen of one quantity means nothing for another.
    return (
      <PlottedAtRest key={`${name} in ${unitOf(swept.axis)}`} {...rest} job={shown.job} several={runs} swept={swept}>
        {side}
      </PlottedAtRest>
    );
  }
  const restedAt = old?.value?.axis === null ? old.value.values : undefined;
  return (
    <div className="sm-curves">
      <div className="sm-rest">
        {latest?.failure && <ErrorNote>The curves could not be read. {latest.failure.message}</ErrorNote>}
        {run && (
          <Resting
            {...rest}
            job={shown.job}
            heading={runs ? "As drawn" : "Value"}
            values={run.values}
            before={restedAt}
          />
        )}
        {run && rest.offer?.({ job: shown.job, of: [] })}
      </div>
      <div className="sm-side">{side}</div>
    </div>
  );
}

interface RestingProps extends Omit<CurvesProps, "before" | "several" | "offer" | "children"> {
  heading: string;
  values: Curve[];
  before: Curve[] | undefined;
}

function Resting({ ask, job, values: all, picked, explain, held, ...rest }: RestingProps) {
  const values = useMemo(() => all.filter(({ run = AS_DRAWN }) => run === AS_DRAWN), [all]);
  const absent = useMemo(() => {
    const known = new Set(values.map(keyOf));
    return picked.filter((of) => !known.has(keyOf(of)));
  }, [values, picked]);
  const missing = useReasons(ask, job, absent);
  return <RestTable {...rest} {...{ values, picked, absent, missing, held, explain }} />;
}

interface AtRestProps extends Omit<CurvesProps, "before"> {
  several: Several;
  swept: SweptValues;
}

/** At rest, every net and pin has a single curve, which goes over the values that were tried. */
function PlottedAtRest({ ask, job, swept, ...rest }: AtRestProps) {
  const askOver = useMemo(() => askOverValues(ask, swept), [ask, swept]);
  const course = useMemo((): Course => {
    const { axis, places } = swept;
    return { job, axis, whole: around(axis, places.map(({ value }) => value)) };
  }, [job, swept]);
  return <Plotted {...rest} ask={askOver} course={course} atRestOver={swept} before={undefined} />;
}

interface PlottedProps extends Omit<CurvesProps, "job" | "before"> {
  course: Course;
  /** What a circuit at rest was tried with. */
  atRestOver?: SweptValues;
  before: Course | undefined;
}

const NO_RUNS: ShownRun[] = [];

function Plotted(props: PlottedProps) {
  const { ask, course, several, atRestOver, before, picked, held, onTakeAway, explain, offer, children } = props;
  const pane = useRef<HTMLDivElement>(null);
  const size = useSize(pane);
  const width = plotWidth(size);
  const [zoom, setZoom] = useState<Range | null>(null);
  const [place, setPlace] = useState<number>();
  const { axis, whole } = course;
  const view = useMemo(() => (zoom ? within(axis, zoom, whole) : whole), [axis, whole, zoom]);

  const runs = atRestOver ? undefined : several;
  const latest = useDrawn(ask, course, runs?.runs ?? NO_RUNS, picked, zoom && view, width);
  const earlier = useDrawn(ask, before, NO_RUNS, picked, zoom && view, width);
  const lines = useMemo(() => latest.linesIn(view), [latest, view]);
  const old = useMemo(() => (before ? earlier.linesIn(view) : []), [before, earlier, view]);

  const places = useMemo(() => atRestOver?.places.map(({ value }) => value), [atRestOver]);
  // At rest a place on the axis is a run, which then stands out in the pictures of the measurements as well.
  const pointed = atRestOver ? atRestOver.places.find(({ run }) => run === several?.chosen)?.value : place;
  const point = atRestOver
    ? (to: number | undefined) => several?.onHover(atRestOver.places.find(({ value }) => value === to)?.run)
    : setPlace;
  const pointer = pointed !== undefined && pointed >= view[0] && pointed <= view[1] ? pointed : undefined;

  const drawn = picked.filter((of) => lines.some((line) => keyOf(line.of) === keyOf(of))).map(withoutColor);
  const [from = "", to = ""] = view.map((end) => placeInWords(end, axis, view, width));
  // At rest there are no points between which a part could go.
  const part = zoom && !atRestOver ? { range: view, from, to } : undefined;

  const table = { picked, lines, held, axis, view, width, pointer, onTakeAway, explain, missing: latest.missing };
  return (
    <div className="sm-curves">
      <CurveChart
        {...{ pane, size, axis, places, whole, view, lines, pointer }}
        over={atRestOver && several ? several.name : axis === "Hz" ? "frequency" : "time"}
        before={old}
        chosen={runs?.chosen}
        onRun={runs?.onClick}
        onView={(next) => setZoom(next === whole ? null : next)}
        onPointer={point}
      >
        {picked.length === 0 && <p className="sm-hint">Click a net or a pin in the schematic to see its curve.</p>}
      </CurveChart>
      <div className="sm-side">
        {latest.failure && <ErrorNote>The curves could not be read. {latest.failure.message}</ErrorNote>}
        {picked.length > 0 &&
          (runs ? (
            <RunTable {...table} several={{ ...runs, runs: latest.runs }} />
          ) : (
            <CurveTable {...table} before={before && old} />
          ))}
        {children}
      </div>
      {offer?.({ job: course.job, of: drawn, part })}
    </div>
  );
}
