import type { DisplayUnits, NetClass } from "../../../shared/contract";
import { LengthProperty, type Send } from "../../../shared/ui";

interface ClassFieldsProps {
  values: NetClass;
  units: DisplayUnits;
  send: Send<NetClass>;
}

/** What tracks and vias of a class start with, and the distance that they keep. */
export function ClassFields({ values, units, send }: ClassFieldsProps) {
  const field = (label: string, name: keyof NetClass) => (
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
    </div>
  );
}
