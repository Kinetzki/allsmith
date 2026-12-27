import type { Measured, Runs } from "../../../shared/contract";
import { Section } from "../../../shared/ui";
import { formatQuantity } from "../../../shared/units/quantity";
import type { Several } from "../curves/useSeveral";
import { Influences } from "./Influences";
import { Judged, judgementOn, Verdict } from "./Judged";
import { Notes } from "./Measurements";
import { OverValues } from "./OverValues";

interface SpreadsProps {
  measurements: Measured[];
  runs: Runs;
  several: Several;
}

/** What each measurement has come to in several runs, and what it depends on. */
export function Spreads({ measurements, runs, several }: SpreadsProps) {
  if (measurements.length === 0) return null;
  const { tolerances, values } = runs;
  const { swept } = several;
  return (
    <Section title="Measurements" actions={<Verdict measurements={measurements} />}>
      {measurements.map((measured, place) => {
        const judgement = judgementOn(measured);
        const influences = tolerances?.influences[place] ?? [];
        return (
          <div key={measured.name} className="sm-spread" role="group" aria-label={measured.name}>
            <header>
              <h3>{measured.name}</h3>
              {judgement && <Judged as={judgement} />}
            </header>
            <Notes on={measured} />
            <Numbers {...{ measured, runs, several }} />
            {"spread" in measured && values && swept && swept.places.length > 1 && (
              <OverValues {...{ measured, place, values, several, swept }} />
            )}
            {influences.length > 0 && <Influences influences={influences} unit={measured.unit} />}
          </div>
        );
      })}
    </Section>
  );
}

function Numbers({ measured, runs, several }: Omit<SpreadsProps, "measurements"> & { measured: Measured }) {
  if (!("spread" in measured)) return null;
  const { lowest, highest, as_drawn, passed, without_value } = measured.spread;
  const write = (value: number) => formatQuantity(value, measured.unit);
  // "Extremes" looks for the worst. How many of its runs are good says nothing about the circuits that are built.
  const isCounted = passed !== undefined && !runs.tolerances?.influences.length;
  const placeOf = (run: number) => runs.values && several.runs.find((one) => one.run === run)?.name;
  const facts: [name: string, value: string, at?: string][] = [
    ...(as_drawn === undefined ? [] : [["As drawn", write(as_drawn)] as [string, string]]),
    ["Lowest", write(lowest.value), placeOf(lowest.run)],
    ["Highest", write(highest.value), placeOf(highest.run)],
    ...(isCounted ? [["Passed", `${passed} of ${runs.done}`] as [string, string]] : []),
  ];
  return (
    <>
      <dl className="sm-numbers">
        {facts.map(([name, value, at]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd>{value}</dd>
            {at && <dd className="sm-reason">at {at}</dd>}
          </div>
        ))}
      </dl>
      {without_value > 0 && (
        <p className="sm-reason">{without_value === 1 ? "1 run has" : `${without_value} runs have`} no value.</p>
      )}
    </>
  );
}
