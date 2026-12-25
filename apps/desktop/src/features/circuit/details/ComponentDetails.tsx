import type { Component, ComponentChange } from "../../../shared/contract";
import { nameIn } from "../../../shared/flat/facts";
import { LONGEST_NAME, LONGEST_TEXT } from "../../../shared/model/limits";
import { CheckProperty, Facts, TextProperty } from "../../../shared/ui";
import { correct } from "../corrections";
import type { OpenPage } from "../model/open";
import { FieldList } from "./FieldList";
import { FootprintProperty } from "./FootprintProperty";
import { PinNets } from "./PinNets";
import { RestOfUnits } from "./RestOfUnits";

export function ComponentDetails({ open, component }: { open: OpenPage; component: Component }) {
  const { reference, value, symbol, fitted, presence, fields } = component;
  const set = (change: Omit<ComponentChange, "component">, label = "Change component") =>
    correct(open.circuit.id, [{ type: "change_component", component: component.id, ...change }], label);
  return (
    <div className="fl-form">
      <TextProperty
        label="Reference"
        value={reference}
        maxLength={LONGEST_NAME}
        send={(next) => set({ reference: next }, "Change reference")}
      />
      <TextProperty
        label="Value"
        value={value}
        maxLength={LONGEST_TEXT}
        send={(next) => set({ value: next }, "Change value")}
      />
      <FootprintProperty open={open} components={[component]} />
      <Facts facts={[["Symbol", nameIn(open.project.symbols, symbol)]]} />
      <RestOfUnits open={open} component={component} />
      <div>
        <CheckProperty label="Fitted" value={fitted} send={(next) => set({ fitted: next })} />
        <CheckProperty label="On the board" value={presence.on_board} send={(next) => set({ on_board: next })} />
        <CheckProperty label="In the bill of materials" value={presence.in_bill} send={(next) => set({ in_bill: next })} />
        <CheckProperty
          label="In the placement list"
          value={presence.in_placement}
          send={(next) => set({ in_placement: next })}
        />
      </div>
      <FieldList fields={fields} send={(changed, label) => set({ fields: changed }, label)} />
      <PinNets open={open} component={component} />
    </div>
  );
}
