import { useMemo } from "react";

import type { CircuitId, Series, SimulatedPart, Swept, Tolerances, Unit, Variation } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { toFailure } from "../../../shared/ipc/failure";
import { useSession } from "../../../shared/state/session";
import { useReply } from "../../../shared/state/useReply";
import {
  CountProperty,
  ElectricProperty,
  OptionalElectricProperty,
  Section,
  SelectProperty,
  TextProperty,
} from "../../../shared/ui";
import { formatQuantity } from "../../../shared/units/quantity";
import type { Change } from "./corrections";
import type { FormPart } from "./ItemList";
import {
  keyOfSwept,
  listAsText,
  listFrom,
  nameOfSwept,
  SERIES,
  seriesAs,
  sweepables,
  sweepOf,
  TEMPERATURES,
  TOLERANCES,
  type Varied,
  VARIED,
  wayAs,
  WAYS,
} from "./variation";

type Of<T extends Variation["type"]> = Extract<Variation, { type: T }>;

interface PartProps<T extends Variation["type"]> extends Pick<FormPart, "circuit" | "setup"> {
  variation: Of<T>;
  change: Change<Of<T>>;
}

/** What is tried besides the circuit as it is drawn. Each value is a run of its own (D79). */
export function VariationFields({ circuit, setup, correct }: Pick<FormPart, "circuit" | "setup" | "correct">) {
  const { variation } = setup;
  const set = (make: (latest: Variation | null) => Variation | null) =>
    correct((latest) => ({ ...latest, variation: make(latest.variation) }), "Change variation");
  const changeOf =
    <T extends Variation["type"]>(type: T): Change<Of<T>> =>
    (change) =>
      set((latest) => (latest?.type === type ? change(latest as Of<T>) : latest));

  const choose = async (varied: Varied) => {
    if (varied === "nothing") return set(() => null);
    if (varied !== "sweep") return set(() => (varied === "temperatures" ? TEMPERATURES : TOLERANCES));
    try {
      const [first] = sweepables(setup, await backend.simulation.parts(circuit.id));
      if (!first) return "Nothing here has a value that can vary. Add a source with a constant value first.";
      return await set(() => sweepOf(first));
    } catch (cause) {
      return toFailure(cause).message;
    }
  };

  return (
    <Section title="Variation">
      <div className="fl-form">
        <SelectProperty label="Vary" value={variation?.type ?? "nothing"} options={VARIED} send={choose} />
        {variation?.type === "sweep" && (
          <SweepFields {...{ circuit, setup, variation }} change={changeOf("sweep")} />
        )}
        {variation?.type === "temperatures" && (
          <SeriesFields
            series={variation.values}
            unit="°C"
            change={(change) => changeOf("temperatures")((latest) => ({ ...latest, values: change(latest.values) }))}
          />
        )}
        {variation?.type === "tolerances" && (
          <ToleranceFields {...{ circuit, setup, variation }} change={changeOf("tolerances")} />
        )}
      </div>
    </Section>
  );
}

function SweepFields({ circuit, setup, variation: { of, values }, change }: PartProps<"sweep">) {
  const parts = useParts(circuit.id);
  const all = useMemo(() => sweepables(setup, parts ?? []), [setup, parts]);
  const chosen = all.find((one) => keyOfSwept(one.of) === keyOfSwept(of));
  const options = all.map((one) => ({
    value: keyOfSwept(one.of),
    label: `${one.name}, ${formatQuantity(one.value, one.unit)}`,
    group: "source" in one.of ? "Sources" : "Parts",
  }));
  return (
    <>
      <SelectProperty
        label="Value of"
        value={keyOfSwept(of)}
        options={chosen ? options : [withoutValue(of, parts !== undefined), ...options]}
        send={async (key) => {
          const next = all.find((one) => keyOfSwept(one.of) === key);
          return next && change(() => sweepOf(next));
        }}
      />
      {chosen && (
        <SeriesFields
          key={keyOfSwept(of)}
          series={values}
          unit={chosen.unit}
          change={(make) => change((latest) => ({ ...latest, values: make(latest.values) }))}
        />
      )}
    </>
  );
}

const withoutValue = (of: Swept, isKnown: boolean) => ({
  value: keyOfSwept(of),
  label: isKnown ? `${nameOfSwept(of)}: has no value that can vary` : nameOfSwept(of),
});

/** How the components of a circuit are simulated. Nothing until the app has said so. */
function useParts(circuit: CircuitId): SimulatedPart[] | undefined {
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  return useReply(JSON.stringify([circuit, revision]), () => backend.simulation.parts(circuit))?.value;
}

type Evenly = Extract<Series, { range: unknown }>["range"];

function SeriesFields({ series, unit, change }: { series: Series; unit: Unit; change: Change<Series> }) {
  const set = (part: Partial<Evenly>) =>
    change((latest) => ("range" in latest ? { range: { ...latest.range, ...part } } : latest));
  return (
    <>
      <SelectProperty
        label="Values"
        value={"range" in series ? "range" : "list"}
        options={SERIES}
        send={(type) => change((latest) => seriesAs(type, latest))}
      />
      {"range" in series ? (
        <>
          <ElectricProperty label="First" unit={unit} value={series.range.from} send={(from) => set({ from })} />
          <ElectricProperty label="Last" unit={unit} value={series.range.to} send={(to) => set({ to })} />
          <CountProperty label="How many" value={series.range.count} send={(count) => set({ count })} />
        </>
      ) : (
        <TextProperty
          label="List"
          hint="With commas between the values."
          hasLines
          value={listAsText(series.list, unit)}
          send={async (text) => {
            const list = listFrom(text, unit);
            return typeof list === "string" ? list : change(() => ({ list }));
          }}
        />
      )}
    </>
  );
}

const KINDS: { kind: keyof Tolerances; label: string }[] = [
  { kind: "resistors", label: "Resistors" },
  { kind: "capacitors", label: "Capacitors" },
  { kind: "inductors", label: "Inductors" },
  { kind: "sources", label: "Sources" },
];

function ToleranceFields({ setup, variation: { way, of }, change }: PartProps<"tolerances">) {
  const setRandom = (part: { runs?: number; starting_number?: number }) =>
    change((latest) => (latest.way.type === "random" ? { ...latest, way: { ...latest.way, ...part } } : latest));
  return (
    <>
      <SelectProperty
        label="Way"
        value={way.type}
        options={WAYS}
        hint={hintFor(way.type, setup.measurements.length > 0)}
        send={(type) => change((latest) => ({ ...latest, way: wayAs(type) }))}
      />
      {way.type === "random" && (
        <>
          <CountProperty label="Runs" value={way.runs} send={(runs) => setRandom({ runs })} />
          <CountProperty
            label="Starting number"
            hint="The same number gives the same values again."
            value={way.starting_number}
            send={(starting_number) => setRandom({ starting_number })}
          />
        </>
      )}
      {KINDS.map(({ kind, label }) => (
        <OptionalElectricProperty
          key={kind}
          label={label}
          unit="%"
          placeholder="As drawn"
          value={of[kind]}
          send={(percent) => change((latest) => ({ ...latest, of: { ...latest.of, [kind]: percent } }))}
        />
      ))}
      <p className="ui-field-hint">The field Tolerance of a component comes before these.</p>
    </>
  );
}

function hintFor(way: "extremes" | "random", hasMeasurements: boolean): string {
  if (way === "random") return "Every value is equally likely within its tolerance.";
  return hasMeasurements
    ? "Sets every part to the end that pushes a measurement farthest."
    : "This needs a measurement that the parts can push.";
}
