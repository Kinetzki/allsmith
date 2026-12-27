import type { Circuit, Demand, Load } from "../../../shared/contract";
import { LONGEST_NAME } from "../../../shared/model/limits";
import { ElectricProperty, SelectProperty, type Send, TextProperty } from "../../../shared/ui";
import { newLoad } from "./beginnings";
import { type FormPart, ItemList } from "./ItemList";
import { EndProperties, PlaceProperty } from "./PlaceProperty";
import { loadInWords } from "./signals";

/** What else draws a current, such as a motor that is no part of the circuit. */
export function Loads(part: FormPart) {
  const { circuit } = part;
  return (
    <ItemList
      {...part}
      list="loads"
      inWords={(load) => ({ name: load.name, summary: loadInWords(load) })}
      question={(add) => (
        <PlaceProperty
          label="Plus"
          circuit={circuit}
          autoPick
          value={null}
          send={(plus) => add((latest) => newLoad(plus, latest))}
        />
      )}
    >
      {(load, change) => (
        <LoadFields {...{ circuit, load }} set={(part) => change((latest) => ({ ...latest, ...part }))} />
      )}
    </ItemList>
  );
}

const KINDS = [
  { value: "current", label: "A constant current" },
  { value: "resistance", label: "A resistance" },
] as const;

const USUAL: Record<"current" | "resistance", Demand> = {
  current: { current: 0.01 },
  resistance: { resistance: 1000 },
};

function LoadFields({ circuit, load, set }: { circuit: Circuit; load: Load; set: Send<Partial<Load>> }) {
  const { name, plus, minus, draws } = load;
  return (
    <>
      <EndProperties {...{ circuit, plus, minus, set }} />
      <SelectProperty
        label="Acts as"
        value={"current" in draws ? "current" : "resistance"}
        options={KINDS}
        send={(kind) => set({ draws: USUAL[kind] })}
      />
      {"current" in draws ? (
        <ElectricProperty
          key="current"
          label="Current"
          unit="A"
          value={draws.current}
          send={(current) => set({ draws: { current } })}
        />
      ) : (
        <ElectricProperty
          key="resistance"
          label="Resistance"
          unit="Ω"
          value={draws.resistance}
          send={(resistance) => set({ draws: { resistance } })}
        />
      )}
      <TextProperty label="Name" maxLength={LONGEST_NAME} value={name} send={(next) => set({ name: next })} />
    </>
  );
}
