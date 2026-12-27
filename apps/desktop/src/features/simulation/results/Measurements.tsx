import type { Measured, NoValue } from "../../../shared/contract";
import { Section } from "../../../shared/ui";
import { namesInWords } from "../../../shared/units/count";
import { formatQuantity } from "../../../shared/units/quantity";
import { limitsInWords } from "../setup/measuring";
import { Judged, judgementOn, Verdict } from "./Judged";

const REASONS: Record<NoValue, string> = {
  net_is_held: "Nothing holds its net at a voltage.",
  not_simulated: "The part is left out, or there is nothing to simulate for it.",
  outside_the_simulation: "The simulation does not go that far.",
  never_reached: "The curve does not get there.",
  no_period: "The curve does not repeat itself.",
  not_recorded: "Nothing of the kind was recorded.",
};

/** What the test setup measures, and whether it lies within its limits. */
export function Measurements({ measurements }: { measurements: Measured[] }) {
  if (measurements.length === 0) return null;
  const areJudged = measurements.some(judgementOn);
  return (
    <Section title="Measurements" actions={<Verdict measurements={measurements} />}>
      <table className="ui-table sm-values" aria-label="Measurements">
        <thead>
          <tr>
            <th>Name</th>
            <th className="ui-number">Value</th>
            {areJudged && <th className="sm-judged">Limits</th>}
          </tr>
        </thead>
        <tbody>
          {measurements.map((measured) => {
            const judgement = judgementOn(measured);
            return (
              <tr key={measured.name}>
                <td>
                  {measured.name}
                  <Notes on={measured} />
                </td>
                <td className="ui-number">
                  {"value" in measured ? formatQuantity(measured.value, measured.unit) : "No value"}
                </td>
                {areJudged && <td className="sm-judged">{judgement && <Judged as={judgement} />}</td>}
              </tr>
            );
          })}
        </tbody>
      </table>
    </Section>
  );
}

/** The limits of a measurement, why it has no value, and what is missing in it. */
export function Notes({ on: measured }: { on: Measured }) {
  const { at_least, at_most, unit, without = [] } = measured;
  const limits = limitsInWords(at_least, at_most, unit);
  const are = without.length === 1 ? "is" : "are";
  const notes = [
    ...(limits ? [limits] : []),
    ...("no_value" in measured ? [REASONS[measured.no_value]] : []),
    ...(without.length > 0 ? [`Without ${namesInWords(without)}, which ${are} left out.`] : []),
  ];
  return notes.map((note) => (
    <p key={note} className="sm-reason">
      {note}
    </p>
  ));
}
