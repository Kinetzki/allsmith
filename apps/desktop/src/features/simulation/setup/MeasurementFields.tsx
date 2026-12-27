import { useMemo, useState } from "react";

import type { Calculation, Circuit, Measurand, Measurement, Reading, Towards } from "../../../shared/contract";
import { compareNames } from "../../../shared/flat/listing";
import { LONGEST_NAME } from "../../../shared/model/limits";
import {
  ElectricProperty,
  OptionalElectricProperty,
  type Option,
  Select,
  SelectProperty,
  type Send,
  TextProperty,
} from "../../../shared/ui";
import { newMeasurement } from "./beginnings";
import { type FormPart, ItemList } from "./ItemList";
import {
  canBePartial,
  limitsInWords,
  measuredUnit,
  type Measuring,
  readingAs,
  READINGS,
  remeasured,
  valueUnit,
} from "./measuring";
import { EndProperties, PinProperty, PlaceProperty } from "./PlaceProperty";

/** What is read from the curves, and within which limits it should lie. */
export function Measurements(part: FormPart) {
  const { circuit, setup } = part;
  const { calculation } = setup;
  return (
    <ItemList
      {...part}
      list="measurements"
      inWords={(one) => ({ name: one.name, summary: limitsInWords(one.at_least, one.at_most, valueUnit(one)) })}
      question={(add) => (
        <NewMeasurement {...{ circuit, calculation }} send={(of) => add((latest) => newMeasurement(of, latest))} />
      )}
    >
      {(measurement, change) => (
        <MeasurementFields
          {...{ circuit, calculation, measurement }}
          set={(partOf) =>
            change((latest, all) => {
              const others = all.flatMap((one) => (one === latest ? [] : [one.name]));
              return remeasured(latest, partOf(latest), others);
            })
          }
        />
      )}
    </ItemList>
  );
}

const MEASURED: Option<Measuring>[] = [
  { value: "voltage", label: "A voltage" },
  { value: "current", label: "A current" },
  { value: "power", label: "A power" },
];

interface NewMeasurementProps {
  circuit: Circuit;
  calculation: Calculation;
  send: Send<Measurand>;
}

function NewMeasurement({ circuit, calculation, send }: NewMeasurementProps) {
  const [what, setWhat] = useState<Measuring>("voltage");
  const hasPower = calculation.type !== "over_frequency";
  return (
    <>
      <Select<Measuring>
        label="Measure"
        value={what}
        options={MEASURED.filter(({ value }) => hasPower || value !== "power")}
        onChange={setWhat}
      />
      {what === "voltage" && (
        <PlaceProperty
          label="Plus"
          circuit={circuit}
          autoPick
          value={null}
          send={(plus) => send({ voltage: { plus, minus: null } })}
        />
      )}
      {what === "current" && (
        <PinProperty label="Into pin" circuit={circuit} autoPick value="" send={(current) => send({ current })} />
      )}
      {what === "power" && <ComponentProperty circuit={circuit} value="" send={(power) => send({ power })} />}
    </>
  );
}

function ComponentProperty({ circuit, ...rest }: { circuit: Circuit; value: string; send: Send<string> }) {
  const options = useMemo(() => {
    const names = circuit.components.map(({ reference }) => reference).toSorted(compareNames);
    return names.map((name) => ({ value: name, label: name }));
  }, [circuit]);
  return <SelectProperty label="Of" options={options} {...rest} />;
}

interface MeasurementFieldsProps {
  circuit: Circuit;
  calculation: Calculation;
  measurement: Measurement;
  /** Changes only a part, which is made from the latest measurement. */
  set: Send<(latest: Measurement) => Partial<Measurement>>;
}

function MeasurementFields({ circuit, calculation, measurement, set }: MeasurementFieldsProps) {
  const { name, value, during, at_least, at_most } = measurement;
  const unit = valueUnit(measurement);
  const readings = READINGS[calculation.type];
  const read = (type: Reading["type"]) => {
    const next = { value: readingAs(type, calculation) };
    return set(() => (canBePartial(next, calculation) ? next : { ...next, during: null }));
  };
  const setPart = (part: { from: number } | { to: number | null }) =>
    set((latest) => {
      const { from, to } = { from: 0, to: null, ...latest.during, ...part };
      return { during: from === 0 && to === null ? null : { from, to } };
    });
  return (
    <>
      <MeasurandFields {...{ circuit, measurement, set }} />
      {readings.length > 1 && <SelectProperty label="Value" value={value.type} options={readings} send={read} />}
      <ReadingFields key={value.type} {...{ measurement, set }} />
      {canBePartial(measurement, calculation) && (
        <>
          <OptionalElectricProperty
            label="From"
            unit="s"
            placeholder="The start"
            value={during && during.from}
            send={(from) => setPart({ from: from ?? 0 })}
          />
          <OptionalElectricProperty
            label="To"
            unit="s"
            placeholder="The end"
            value={during && during.to}
            send={(to) => setPart({ to })}
          />
        </>
      )}
      <OptionalElectricProperty
        label="At least"
        unit={unit}
        placeholder="No limit"
        value={at_least}
        send={(next) => set(() => ({ at_least: next }))}
      />
      <OptionalElectricProperty
        label="At most"
        unit={unit}
        placeholder="No limit"
        value={at_most}
        send={(next) => set(() => ({ at_most: next }))}
      />
      <TextProperty label="Name" maxLength={LONGEST_NAME} value={name} send={(next) => set(() => ({ name: next }))} />
    </>
  );
}

type PartFieldsProps = Pick<MeasurementFieldsProps, "measurement" | "set">;

function MeasurandFields({ circuit, measurement: { of }, set }: PartFieldsProps & { circuit: Circuit }) {
  if ("power" in of) {
    return <ComponentProperty circuit={circuit} value={of.power} send={(power) => set(() => ({ of: { power } }))} />;
  }
  if ("current" in of) {
    const send = (current: string) => set(() => ({ of: { current } }));
    return <PinProperty label="Into pin" circuit={circuit} value={of.current} send={send} />;
  }
  const { voltage } = of;
  return (
    <EndProperties
      {...{ circuit, ...voltage }}
      set={(ends) =>
        set((latest) => ("voltage" in latest.of ? { of: { voltage: { ...latest.of.voltage, ...ends } } } : {}))
      }
    />
  );
}

const DIRECTIONS: Option<Towards>[] = [
  { value: "higher_frequencies", label: "Higher frequencies" },
  { value: "lower_frequencies", label: "Lower frequencies" },
];

/** Changes a number of what is read, unless something else is read by now. */
const readWith =
  <R extends Reading>(reading: R, number: Partial<R>) =>
  ({ value }: Measurement): Partial<Measurement> =>
    value.type === reading.type ? { value: { ...reading, ...number } } : {};

/** The number that some values need, such as the time that they belong to. */
function ReadingFields({ measurement: { of, value }, set }: PartFieldsProps) {
  switch (value.type) {
    case "at_time": {
      const send = (time: number) => set(readWith(value, { time }));
      return <ElectricProperty label="Time" unit="s" value={value.time} send={send} />;
    }
    case "reached": {
      const send = (level: number) => set(readWith(value, { level }));
      return <ElectricProperty label="Reaches" unit={measuredUnit(of)} value={value.level} send={send} />;
    }
    case "gain":
    case "angle": {
      const send = (frequency: number) => set(readWith(value, { frequency }));
      return <ElectricProperty label="Frequency" unit="Hz" value={value.frequency} send={send} />;
    }
    case "cutoff": {
      const send = (towards: Towards) => set(readWith(value, { towards }));
      return <SelectProperty label="Towards" value={value.towards} options={DIRECTIONS} send={send} />;
    }
    default:
      return null;
  }
}
