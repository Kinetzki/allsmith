import { useState } from "react";

import type { Component, ModelSource } from "../../../shared/contract";
import type { StatedPins } from "../../../shared/ipc/backend";
import { toFailure } from "../../../shared/ipc/failure";
import { giveSimulationModel } from "../../../shared/state/session";
import { useAction } from "../../../shared/ui";
import type { OpenPage } from "../model/open";
import { DataSheetDialog } from "./DataSheetDialog";
import { FileDialog } from "./FileDialog";
import { pinsNow, pinsQuestion, type Question } from "./giving";
import { PinsDialog } from "./PinsDialog";

interface ModelDialogsProps {
  open: OpenPage;
  component: Component;
  question: Question;
  onClose(): void;
}

/**
 * Asks for what a simulation model needs. When the pins have to be stated as well, that is a question of its own above
 * the first one, so that a step back loses nothing.
 */
export function ModelDialogs({ open: { project, circuit }, component, question, onClose }: ModelDialogsProps) {
  const [aboutPins, setAboutPins] = useState(question.type === "pins" ? question : undefined);
  const { busy, failure, run, clear } = useAction();
  const { id, reference, simulation, value } = component;

  const give = (source: ModelSource, pins: StatedPins[] | null) => {
    if (busy) return;
    void run(async () => {
      try {
        await giveSimulationModel(circuit.id, id, source, pins);
        onClose();
      } catch (cause) {
        const asked = pinsQuestion(source, toFailure(cause));
        if (!asked) throw cause;
        setAboutPins(asked);
      }
    });
  };
  const back = () => {
    clear();
    if (question.type === "pins") onClose();
    else setAboutPins(undefined);
  };

  const action = `Use for ${reference || "this component"}`;
  const first = { action, failure: aboutPins ? null : failure, onCancel: onClose };
  const present = simulation?.type === "model" ? simulation.model : undefined;
  return (
    <>
      {question.type === "data_sheet" && (
        <DataSheetDialog
          {...first}
          kinds={question.kinds}
          present={project.simulation_models.find((model) => model.id === present)}
          pinsFor={({ pins }) => pinsNow(simulation, pins)}
          onGive={give}
        />
      )}
      {question.type === "file" && (
        <FileDialog {...first} picked={question.picked} value={value} onGive={(source) => give(source, null)} />
      )}
      {aboutPins && (
        <PinsDialog
          action={action}
          failure={failure}
          unmatched={aboutPins.unmatched}
          onGive={(pins) => give(aboutPins.source, pins)}
          onCancel={back}
        />
      )}
    </>
  );
}
