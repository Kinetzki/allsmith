import { useMemo } from "react";

import type { Circuit, SavedSetup } from "../../../shared/contract";
import { netNames } from "../../../shared/flat/netNames";
import { LONGEST_NAME } from "../../../shared/model/limits";
import { useProject } from "../../../shared/state/session";
import { LateRefusals, TextProperty } from "../../../shared/ui";
import { CalculationFields } from "./CalculationFields";
import { correctorOf, renameSetup } from "./corrections";
import { type FormPart, ItemList } from "./ItemList";
import { useOpened } from "./items";
import { keepRefusal } from "./lateRefusals";
import { Loads } from "./LoadFields";
import { Measurements } from "./MeasurementFields";
import { NetProperty, PinProperty } from "./PlaceProperty";
import { Sources } from "./SourceFields";
import { VariationFields } from "./VariationFields";

const USUAL_ZERO = "GND";

/** Everything that stands around a circuit while it is simulated. Each finished entry is a change of its own. */
export function SetupForm({ circuit, saved }: { circuit: Circuit; saved: SavedSetup }) {
  const { id, name, setup } = saved;
  const project = useProject();
  const [opened, setOpened] = useOpened(setup);
  const correct = useMemo(() => correctorOf(circuit.id, id), [circuit.id, id]);
  const hasUsualZero = project !== null && netNames(project, circuit).includes(USUAL_ZERO);
  const part: FormPart = { circuit, setup, correct, opened, onOpen: setOpened };
  return (
    <LateRefusals value={(reason) => keepRefusal(circuit.id, { setup: id, reason })}>
      <section className="sm-form" aria-label="Test setup">
        <div className="fl-form">
          <TextProperty
            label="Name"
            maxLength={LONGEST_NAME}
            value={name}
            send={(next) => renameSetup(circuit.id, id, next)}
          />
          <NetProperty
            label="0 V"
            circuit={circuit}
            placeholder={hasUsualZero ? USUAL_ZERO : "The ground symbol"}
            value={setup.zero}
            send={(zero) => correct((latest) => ({ ...latest, zero }), "Change 0 V")}
          />
        </div>
        <Sources {...part} />
        <Loads {...part} />
        <CalculationFields {...part} />
        <VariationFields {...part} />
        <Measurements {...part} />
        <ItemList
          {...part}
          list="currents"
          inWords={(pin) => ({ name: `Current into ${pin}` })}
          question={(add) => (
            <PinProperty
              label="Into pin"
              hint="The voltages of all nets are recorded anyway."
              circuit={circuit}
              autoPick
              value=""
              send={async (pin) =>
                setup.currents.includes(pin) ? "This current is recorded already." : add(() => pin)
              }
            />
          )}
        />
      </section>
    </LateRefusals>
  );
}
