import type { Caption, Component, ComponentChange, UnitPlace } from "../../../shared/contract";
import { CounterpartButton } from "../../../shared/flat/Counterpart";
import { nameIn } from "../../../shared/flat/facts";
import { CAPTIONS } from "../../../shared/model/captions";
import { CheckProperty, Facts } from "../../../shared/ui";
import { correct } from "../corrections";
import { captionOf } from "../model/items";
import type { OpenPage } from "../model/open";
import { SimulationProperty } from "../simulation/SimulationProperty";
import { CaptionProperty } from "./CaptionProperty";
import { FieldList } from "./FieldList";
import { FootprintProperty } from "./FootprintProperty";
import { PinNets } from "./PinNets";
import { RestOfUnits } from "./RestOfUnits";

interface ComponentDetailsProps {
  open: OpenPage;
  component: Component;
  /** The unit that is selected. */
  place: UnitPlace;
}

export function ComponentDetails({ open, component, place }: ComponentDetailsProps) {
  const { symbol, fitted, presence, fields } = component;
  const set = (change: Omit<ComponentChange, "component">, label = "Change component") =>
    correct(open.circuit.id, [{ type: "change_component", component: component.id, ...change }], label);
  const show = (which: Caption, isShown: boolean) => {
    const step = { type: "place_text", component: component.id, unit: place.unit, which, hidden: !isShown } as const;
    return correct(open.circuit.id, [step], `${isShown ? "Show" : "Hide"} ${which}`);
  };
  return (
    <div className="fl-form">
      {CAPTIONS.map((caption) => (
        <CaptionProperty key={caption} open={open} component={component} caption={caption} />
      ))}
      <FootprintProperty open={open} components={[component]} />
      <Facts facts={[["Symbol", nameIn(open.project.symbols, symbol)]]} />
      <RestOfUnits open={open} component={component} />
      <div className="ui-chooser">
        <CounterpartButton sought={{ component: component.id }} />
      </div>
      <SimulationProperty open={open} component={component} />
      <div>
        <CheckProperty label="Fitted" value={fitted} send={(next) => set({ fitted: next })} />
        <CheckProperty label="On the board" value={presence.on_board} send={(next) => set({ on_board: next })} />
        <CheckProperty label="In the bill of materials" value={presence.in_bill} send={(next) => set({ in_bill: next })} />
        <CheckProperty
          label="In the placement list"
          value={presence.in_placement}
          send={(next) => set({ in_placement: next })}
        />
        {CAPTIONS.map((caption) => (
          <CheckProperty
            key={caption}
            label={`Show ${caption}`}
            value={captionOf(open.project, component, place, caption)?.hidden === false}
            send={(isShown) => show(caption, isShown)}
          />
        ))}
      </div>
      <FieldList fields={fields} send={(changed, label) => set({ fields: changed }, label)} />
      <PinNets open={open} component={component} />
    </div>
  );
}
