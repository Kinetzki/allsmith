import type { Circuit, CircuitEdit, CircuitId, Command, SavedSetup, TestSetupId } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";
import { circuitOf } from "../../../shared/model/lookup";
import { apply, applyToLatest, session } from "../../../shared/state/session";
import { stopSimulationsOf } from "../../../shared/state/simulation";
import { Button, DeleteButton, ErrorNote, Menu, type MenuEntry, useAction } from "../../../shared/ui";
import { copyOf, newSetup } from "./beginnings";
import { chooseSetup, showForm } from "./chosen";

const editOf = (circuit: CircuitId, edit: CircuitEdit): Command => ({ type: "edit_circuit", circuit, edits: [edit] });

/** Adds a test setup and opens it, so that it can be filled in. */
async function add(circuit: CircuitId, make: (latest: Circuit) => SavedSetup | undefined): Promise<void> {
  let made: SavedSetup | undefined;
  await applyToLatest(() => {
    const latest = circuitOf(session.get().snapshot?.project, { type: "circuit", id: circuit });
    made = latest && make(latest);
    return made && editOf(circuit, { type: "set_test_setup", test_setup: made });
  }, "Add test setup");
  if (!made) return;
  chooseSetup(circuit, made.id);
  showForm(circuit, true);
}

function copyIn(circuit: Circuit, setup: TestSetupId): SavedSetup | undefined {
  const original = circuit.test_setups.find(({ id }) => id === setup);
  return original && copyOf(original, circuit);
}

/** The name of the test setup that is shown, and the way to the others of the circuit. */
export function SetupChoice({ circuit, chosen }: { circuit: Circuit; chosen: SavedSetup }) {
  const { failure, run } = useAction();
  const setups = circuit.test_setups.map(
    ({ id, name }): MenuEntry => ({
      type: "item",
      label: name,
      checked: id === chosen.id,
      run: () => chooseSetup(circuit.id, id),
    }),
  );
  const create = (make: (latest: Circuit) => SavedSetup | undefined) => void run(() => add(circuit.id, make));
  return (
    <>
      <Menu
        className="sm-setups"
        accessibleName={`Test setup ${chosen.name}`}
        label={
          <>
            <span title={chosen.name}>{chosen.name}</span>
            <Icon name="chevron_down" size={12} />
          </>
        }
        entries={[
          ...setups,
          { type: "separator" },
          { type: "item", label: "New test setup", run: () => create(newSetup) },
          { type: "item", label: "Copy this one", run: () => create((latest) => copyIn(latest, chosen.id)) },
        ]}
        opens="up"
      />
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </>
  );
}

/** Does not ask, because undo brings it back (A390). */
export function DeleteSetup({ circuit, saved }: { circuit: Circuit; saved: SavedSetup }) {
  const { failure, run } = useAction();
  const remove = async () => {
    await apply([editOf(circuit.id, { type: "delete_test_setup", test_setup: saved.id })], "Delete test setup");
    await stopSimulationsOf(saved.id);
  };
  return (
    <>
      <DeleteButton label="Delete the test setup" onDelete={() => void run(remove)} />
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </>
  );
}

/** For a circuit that has none. */
export function FirstSetup({ circuit }: { circuit: Circuit }) {
  const { busy, failure, run } = useAction();
  const create = () => void run(() => add(circuit.id, newSetup));
  return (
    <div className="ui-empty sm-first">
      <p>
        This circuit has no test setup yet. It says what supplies the circuit, what is calculated, and what is measured.
      </p>
      <Button icon="insert" variant="primary" disabled={busy} onClick={create}>
        New test setup
      </Button>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </div>
  );
}
