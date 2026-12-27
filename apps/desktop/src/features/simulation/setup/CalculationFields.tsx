import type { Calculation, Start } from "../../../shared/contract";
import {
  CountProperty,
  ElectricProperty,
  OptionalElectricProperty,
  type Option,
  Section,
  SelectProperty,
} from "../../../shared/ui";
import { withCalculation } from "./beginnings";
import type { FormPart } from "./ItemList";
import { CALCULATIONS } from "./measuring";

const STARTS: Option<Start>[] = [
  { value: "at_rest", label: "As it is at rest" },
  { value: "from_zero", label: "Everything at 0 V" },
];

/** What is calculated with everything that supplies the circuit. */
export function CalculationFields({ setup, correct }: Pick<FormPart, "setup" | "correct">) {
  const { calculation, sources, measurements } = setup;
  const set = (change: Partial<Calculation>) =>
    correct(
      (latest) => ({ ...latest, calculation: { ...latest.calculation, ...change } as Calculation }),
      "Change calculation",
    );
  const choose = async (type: Calculation["type"]) => {
    const power = measurements.find(({ of }) => "power" in of);
    if (type === "over_frequency" && sources.length === 0) return "Add a source first. One has to give the signal.";
    if (type === "over_frequency" && power) return `Delete "${power.name}" first. Over frequency there is no power.`;
    return correct((latest) => withCalculation(latest, type), "Change calculation");
  };
  return (
    <Section title="Calculation">
      <div className="fl-form">
        <SelectProperty label="Calculate" value={calculation.type} options={CALCULATIONS} send={choose} />
        {calculation.type === "over_time" && (
          <>
            <ElectricProperty
              label="Duration"
              unit="s"
              value={calculation.duration}
              send={(duration) => set({ duration })}
            />
            <SelectProperty label="Begin" value={calculation.start} options={STARTS} send={(start) => set({ start })} />
            <OptionalElectricProperty
              label="Largest step"
              unit="s"
              placeholder="Automatic"
              value={calculation.largest_step}
              send={(largest_step) => set({ largest_step })}
            />
          </>
        )}
        {calculation.type === "over_frequency" && (
          <>
            <ElectricProperty label="From" unit="Hz" value={calculation.from} send={(from) => set({ from })} />
            <ElectricProperty label="To" unit="Hz" value={calculation.to} send={(to) => set({ to })} />
            <CountProperty
              label="Points per decade"
              value={calculation.points_per_decade}
              send={(points_per_decade) => set({ points_per_decade })}
            />
            <SelectProperty
              label="Signal from"
              value={calculation.input}
              options={sources.map(({ name }) => ({ value: name, label: name }))}
              send={(input) => set({ input })}
            />
          </>
        )}
      </div>
    </Section>
  );
}
