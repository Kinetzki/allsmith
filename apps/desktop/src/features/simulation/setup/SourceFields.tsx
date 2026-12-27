import type { Circuit, Signal, Source, Supplied, TestSetup } from "../../../shared/contract";
import { LONGEST_NAME } from "../../../shared/model/limits";
import { OptionalElectricProperty, SelectProperty, type Send, TextProperty } from "../../../shared/ui";
import { newSource } from "./beginnings";
import type { Change } from "./corrections";
import { type FormPart, ItemList } from "./ItemList";
import { EndProperties, PlaceProperty } from "./PlaceProperty";
import { SignalFields } from "./SignalFields";
import { signalOf, sourceInWords, sourceUnit } from "./signals";

/** What supplies the circuit. */
export function Sources(part: FormPart) {
  const { circuit, setup, correct } = part;
  const { calculation, variation } = setup;
  const input = "input" in calculation ? calculation.input : undefined;
  const swept = variation?.type === "sweep" && "source" in variation.of ? variation.of.source : undefined;
  const whyNeeded = ({ name }: Source) => {
    if (name === input) return "The calculation takes its signal from this source.";
    return name === swept ? "The variation changes the value of this source." : undefined;
  };
  return (
    <ItemList
      {...part}
      list="sources"
      inWords={(source) => ({ name: source.name, summary: sourceInWords(source) })}
      whyNeeded={whyNeeded}
      question={(add) => (
        <PlaceProperty
          label="Plus"
          circuit={circuit}
          autoPick
          value={null}
          send={(plus) => add((latest) => newSource(plus, latest))}
        />
      )}
    >
      {(source, change, placeIn) => (
        <SourceFields
          {...{ circuit, source, change }}
          rename={(name) => correct((latest) => renamed(latest, placeIn(latest), name), "Rename source")}
        />
      )}
    </ItemList>
  );
}

const GIVEN = [
  { value: "voltage", label: "A voltage" },
  { value: "current", label: "A current" },
] as const;

/** Of a size that harms few circuits. */
const USUAL: Record<"voltage" | "current", Supplied> = {
  voltage: { voltage: { type: "constant", value: 5 } },
  current: { current: { type: "constant", value: 0.01 } },
};

interface SourceFieldsProps {
  circuit: Circuit;
  source: Source;
  change: Change<Source>;
  rename: Send<string>;
}

function SourceFields({ circuit, source, change, rename }: SourceFieldsProps) {
  const { name, plus, minus, gives, inner_resistance } = source;
  const isVoltage = "voltage" in gives;
  const set = (part: Partial<Source>) => change((latest) => ({ ...latest, ...part }));
  return (
    <>
      <EndProperties {...{ circuit, plus, minus, set }} />
      <SelectProperty
        label="Gives"
        value={isVoltage ? "voltage" : "current"}
        options={GIVEN}
        send={(what) => set({ gives: USUAL[what], inner_resistance: null })}
      />
      <SignalFields
        signal={signalOf(source)}
        unit={sourceUnit(source)}
        change={(make) => change((latest) => withSignal(latest, make(signalOf(latest))))}
      />
      {isVoltage && (
        <OptionalElectricProperty
          label="Inner resistance"
          unit="Ω"
          placeholder="None"
          value={inner_resistance}
          send={(next) => set({ inner_resistance: next })}
        />
      )}
      <TextProperty label="Name" maxLength={LONGEST_NAME} value={name} send={rename} />
    </>
  );
}

const withSignal = (source: Source, signal: Signal): Source => ({
  ...source,
  gives: "voltage" in source.gives ? { voltage: signal } : { current: signal },
});

/** Whatever goes by the name of the source follows. */
function renamed(setup: TestSetup, index: number | undefined, name: string): TestSetup {
  const { sources, calculation, variation } = setup;
  const before = index === undefined ? undefined : sources[index]?.name;
  const follow = (used: string) => (used === before ? name : used);
  return {
    ...setup,
    sources: sources.map((source, at) => (at === index ? { ...source, name } : source)),
    calculation: "input" in calculation ? { ...calculation, input: follow(calculation.input) } : calculation,
    variation:
      variation?.type === "sweep" && "source" in variation.of
        ? { ...variation, of: { source: follow(variation.of.source) } }
        : variation,
  };
}
