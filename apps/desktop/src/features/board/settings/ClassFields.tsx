import type { DisplayUnits, NetClass } from "../../../shared/contract";
import { CheckProperty, LengthProperty, OptionalElectricProperty, type Send } from "../../../shared/ui";

interface ClassFieldsProps {
  values: NetClass;
  units: DisplayUnits;
  copperLayers: number;
  send: Send<NetClass>;
}

/** What tracks and vias of a class start with, the distance that they keep, and what they are checked for. */
export function ClassFields({ values, units, copperLayers, send }: ClassFieldsProps) {
  const { current = null, ...withoutCurrent } = values;
  const field = (label: string, name: "clearance" | "track_width" | "via_hole") => (
    <LengthProperty
      label={label}
      units={units}
      value={values[name]}
      send={(next) => send({ ...values, [name]: next })}
    />
  );
  return (
    <div className="bd-columns">
      {field("Distance", "clearance")}
      {field("Track width", "track_width")}
      <LengthProperty
        label="Via diameter"
        units={units}
        value={values.via_diameter}
        // The app would name the hole, which is not what was typed here.
        send={async (next) =>
          next > 0 && next <= values.via_hole ? "Must be larger than the hole." : send({ ...values, via_diameter: next })
        }
      />
      {field("Via hole", "via_hole")}
      <OptionalElectricProperty
        label="Current"
        unit="A"
        value={current}
        placeholder="Not checked"
        send={(next) => send(next === null ? withoutCurrent : { ...values, current: next })}
      />
      {copperLayers === 2 && (
        <CheckProperty
          label="Needs unbroken ground, like USB or clocks"
          value={values.needs_ground ?? false}
          send={(next) => send({ ...values, needs_ground: next })}
        />
      )}
    </div>
  );
}
