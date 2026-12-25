import type { Component, Pin } from "../../../shared/contract";
import { LONGEST_TEXT } from "../../../shared/model/limits";
import { CheckProperty, Facts, TextProperty } from "../../../shared/ui";
import { correct, correctExactly } from "../corrections";
import type { OpenPage } from "../model/open";
import { useNetNames } from "../useNetNames";
import { NetOf } from "./NetOf";

interface PinDetailsProps {
  open: OpenPage;
  /** As the picture calls it. */
  name: string;
  component: Component;
  pin: Pin;
}

/** What is written at a pin is a matter of the pin alone. The wire at it stays as it is. */
export function PinDetails({ open, name, component, pin }: PinDetailsProps) {
  const { id: circuit } = open.circuit;
  const use = component.pins[pin.number];
  const pins = [`${component.id}.${pin.number}`];
  const takeAway = (label: string) =>
    correctExactly(circuit, [{ type: "set_pins", component: component.id, pins: { [pin.number]: null } }], label);
  return (
    <div className="fl-form">
      <TextProperty
        label="Net name"
        value={use?.type === "net" ? use.net : ""}
        hint="At this pin only."
        maxLength={LONGEST_TEXT}
        suggestions={useNetNames(open)}
        send={(net) =>
          net ? correct(circuit, [{ type: "connect", net, pins }], "Connect pin") : takeAway("Take name from pin")
        }
      />
      <CheckProperty
        label="Left open on purpose"
        value={use?.type === "unused"}
        send={(isOpen) =>
          isOpen ? correct(circuit, [{ type: "leave_open", pins }], "Leave pin open") : takeAway("Take mark from pin")
        }
      />
      <NetOf open={open} item={name} />
      <Facts
        facts={[
          ["Number", pin.number],
          ["Name", pin.name || "None"],
          ["Component", component.reference],
        ]}
      />
    </div>
  );
}
