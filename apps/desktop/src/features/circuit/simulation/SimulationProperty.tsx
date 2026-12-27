import { useState } from "react";

import type {
  CircuitId,
  Component,
  ComponentId,
  ComponentSimulation,
  Project,
  SimulatedPart,
} from "../../../shared/contract";
import { AddToLibrary } from "../../../shared/flat/AddToLibrary";
import { Icon } from "../../../shared/icons/Icon";
import { backend } from "../../../shared/ipc/backend";
import { usersOf } from "../../../shared/model/usage";
import { giveSimulationModel, useSession } from "../../../shared/state/session";
import { type Reply, useReply } from "../../../shared/state/useReply";
import { Button, ErrorNote, type Option, Select, useChoice } from "../../../shared/ui";
import { namesInWords } from "../../../shared/units/count";
import { attempt, correctExactly } from "../corrections";
import type { OpenPage } from "../model/open";
import { tellOverPage } from "../refusals";
import { knownPins, othersAlike } from "./alike";
import { pinsQuestion, type Question } from "./giving";
import { ModelDialogs } from "./ModelDialogs";
import { reasonOf, usualName } from "./roles";

const USUAL = "usual";
const LEFT_OUT = "left_out";
/** Followed by the id of a simulation model. */
const MODEL = "model:";
const DATA_SHEET = "data_sheet";
const FILE = "file";
/** These two have buttons instead of options. */
const OTHERS_TOO = "others_too";
const KEEP = "keep";

/** What a component is in simulations, and everything that it can be instead. */
export function SimulationProperty({ open, component }: { open: OpenPage; component: Component }) {
  const { project, circuit } = open;
  const { id, symbol, simulation } = component;
  const parts = useSimulatedParts(circuit.id);
  const part = parts?.value?.find((one) => one.component === id);
  const [question, setQuestion] = useState<Question>();
  const others = othersAlike(circuit, component);

  const set = (components: ComponentId[], next: ComponentSimulation | null, label: string) =>
    correctExactly(circuit.id, [{ type: "set_simulation", components, simulation: next }], label);

  const fromProject = (model: string) => {
    const known = knownPins(project, symbol, model);
    if (known) return set([id], known, "Set simulation model");
    const source = { type: "project", model } as const;
    return attempt(
      circuit.id,
      () => giveSimulationModel(circuit.id, id, source, null),
      (failure) => {
        const asked = pinsQuestion(source, failure);
        setQuestion(asked);
        return asked !== undefined;
      },
    );
  };

  const { refusal, choose } = useChoice((choice: string) => {
    switch (choice) {
      case USUAL:
        return set([id], null, "Change simulation");
      case LEFT_OUT:
        return set([id], { type: "left_out" }, "Leave out of simulations");
      case OTHERS_TOO:
        return set(others.map((one) => one.id), simulation, "Set simulation model");
      case KEEP:
        return set([id], simulation, "Keep simulation model");
      case DATA_SHEET:
        return attempt(circuit.id, async () => {
          setQuestion({ type: "data_sheet", kinds: await backend.simulation.dataSheets() });
        });
      case FILE:
        return attempt(circuit.id, async () => {
          const picked = await backend.simulation.openModels();
          if (picked) setQuestion({ type: "file", picked });
        });
      default:
        return fromProject(choice.slice(MODEL.length));
    }
  });

  const chosen = simulation === null ? USUAL : simulation.type === "left_out" ? LEFT_OUT : MODEL + simulation.model;
  const present = project.simulation_models.find((model) => MODEL + model.id === chosen);
  const hasValues = present?.behavior.origin === "data_sheet";
  const olderValue = present && simulation?.type === "model" ? simulation.for_value : undefined;
  const value = component.value.trim();
  return (
    <div>
      <Select
        label="Simulation"
        value={chosen}
        options={[
          { value: USUAL, label: usualName(project, component, part) },
          { value: LEFT_OUT, label: "Left out on purpose" },
          ...optionsIn(project),
          { value: DATA_SHEET, label: "Values of a data sheet…", group: "Another simulation model" },
          { value: FILE, label: "From a file…", group: "Another simulation model" },
        ]}
        hint={reasonOf(project, component, part)}
        error={refusal}
        onChange={choose}
      />
      {olderValue && (
        <p className="ui-chooser ci-doubt">
          <Icon name="warning" size={14} />
          <span>
            This model was chosen for the value {olderValue}
            {value && `, not for ${value}`}.
          </span>
        </p>
      )}
      <div className="ui-chooser ci-model-actions">
        {olderValue && (
          <Button title="It fits the new value as well" onClick={() => choose(KEEP)}>
            Keep this model
          </Button>
        )}
        {hasValues && <Button onClick={() => choose(DATA_SHEET)}>Change values…</Button>}
        {others.length > 0 && (
          <Button title="They have the same symbol and value" onClick={() => choose(OTHERS_TOO)}>
            Also for {namesInWords(others.map(({ reference }) => reference || "one without a reference"))}
          </Button>
        )}
        <AddToLibrary
          part={{ type: "component", circuit: circuit.id, component: id }}
          button={(props) => (
            <Button title="With its value, footprint and simulation model" {...props}>
              Add to own library
            </Button>
          )}
          onFailure={(failure) => tellOverPage(circuit.id, failure)}
        />
      </div>
      {parts?.failure && <ErrorNote>How it is simulated could not be read. {parts.failure.message}</ErrorNote>}
      {question && (
        <ModelDialogs open={open} component={component} question={question} onClose={() => setQuestion(undefined)} />
      )}
    </div>
  );
}

function optionsIn(project: Project): Option<string>[] {
  const { simulation_models: models } = project;
  return models.map(({ id, name }) => {
    // Once the values of one component have changed, the others still have the one from before.
    const hasTwin = models.some((other) => other.id !== id && other.name === name);
    const users = hasTwin && (namesInWords(usersOf(project, { type: "simulation_model", id }).names) || "unused");
    return { value: MODEL + id, label: users ? `${name} (${users})` : name, group: "In this project" };
  });
}

/** The app looks at the circuit as it is, so that it is asked again after each change. */
function useSimulatedParts(circuit: CircuitId): Reply<SimulatedPart[]> | undefined {
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  return useReply(`${circuit} ${revision}`, () => backend.simulation.parts(circuit));
}
