import type { Signal, Unit } from "../../../shared/contract";
import { ElectricProperty, OptionalElectricProperty, SelectProperty, TextProperty } from "../../../shared/ui";
import type { Change } from "./corrections";
import { pointsAsText, pointsFrom, signalAs, SIGNALS } from "./signals";

interface SignalFieldsProps {
  signal: Signal;
  unit: Unit;
  change: Change<Signal>;
}

/** How a voltage or a current goes on over time. */
export function SignalFields({ signal, unit, change }: SignalFieldsProps) {
  return (
    <>
      <SelectProperty
        label="Shape"
        value={signal.type}
        options={SIGNALS}
        send={(type) => change((latest) => signalAs(type, latest))}
      />
      <Numbers key={`${signal.type} in ${unit}`} {...{ signal, unit, change }} />
    </>
  );
}

/** Changes some numbers of a signal, unless it has another shape by now. */
const setterOf =
  <S extends Signal>(signal: S, change: Change<Signal>) =>
  (numbers: Partial<S>) =>
    change((latest) => (latest.type === signal.type ? { ...latest, ...numbers } : latest));

function Numbers({ signal, unit, change }: SignalFieldsProps) {
  switch (signal.type) {
    case "constant": {
      const set = setterOf(signal, change);
      return (
        <ElectricProperty
          label={unit === "V" ? "Voltage" : "Current"}
          unit={unit}
          value={signal.value}
          send={(value) => set({ value })}
        />
      );
    }
    case "sine": {
      const set = setterOf(signal, change);
      return (
        <>
          <ElectricProperty
            label="Amplitude"
            unit={unit}
            value={signal.amplitude}
            send={(amplitude) => set({ amplitude })}
          />
          <ElectricProperty
            label="Middle"
            unit={unit}
            value={signal.offset}
            send={(offset) => set({ offset })}
          />
          <ElectricProperty
            label="Frequency"
            unit="Hz"
            value={signal.frequency}
            send={(frequency) => set({ frequency })}
          />
        </>
      );
    }
    case "pulses": {
      const set = setterOf(signal, change);
      return (
        <>
          <ElectricProperty label="Low" unit={unit} value={signal.low} send={(low) => set({ low })} />
          <ElectricProperty label="High" unit={unit} value={signal.high} send={(high) => set({ high })} />
          <ElectricProperty
            label="Delay"
            unit="s"
            value={signal.delay}
            send={(delay) => set({ delay })}
          />
          <OptionalElectricProperty
            label="Width"
            unit="s"
            placeholder="Stays high"
            value={signal.width}
            send={(width) => set({ width })}
          />
          <OptionalElectricProperty
            label="Period"
            unit="s"
            placeholder="Only once"
            value={signal.period}
            send={(period) => set({ period })}
          />
          <OptionalElectricProperty
            label="Rise"
            unit="s"
            placeholder="Very short"
            value={signal.rise}
            send={(rise) => set({ rise })}
          />
          <OptionalElectricProperty
            label="Fall"
            unit="s"
            placeholder="Very short"
            value={signal.fall}
            send={(fall) => set({ fall })}
          />
        </>
      );
    }
    case "points":
      return (
        <TextProperty
          label="Points"
          hint="A time and a value in each line. Shift+Enter begins a new line."
          hasLines
          value={pointsAsText(signal.points, unit)}
          send={async (text) => {
            const points = pointsFrom(text, unit);
            return typeof points === "string" ? points : setterOf(signal, change)({ points });
          }}
        />
      );
  }
}
