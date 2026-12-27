import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";

import type { Circuit, NetName, Place, Project } from "../../../shared/contract";
import { netNames } from "../../../shared/flat/netNames";
import { pinsIn } from "../../../shared/flat/pins";
import { toFailure } from "../../../shared/ipc/failure";
import { useIsActivePane } from "../../../shared/state/pane";
import { isPicture } from "../../../shared/renderer/overPicture";
import { useProject } from "../../../shared/state/session";
import { requestPlace, stopPlaceRequest, usePlaceRequester } from "../../../shared/state/simulationPanel";
import { IconButton, type Send, TextProperty } from "../../../shared/ui";
import { lastingPlace, netAt, pinNamed, placeFrom, textOf } from "./places";

interface PlaceFieldProps {
  label: string;
  circuit: Circuit;
  /** What it means when nothing stands there. */
  placeholder?: string;
  hint?: string;
  /** Clicks in the schematic go to this field as soon as it appears, and so does what is typed. */
  autoPick?: boolean;
}

/** What a field takes from the schematic. */
interface Taking {
  prompt: string;
  suggestions(project: Project, circuit: Circuit): string[];
  /** What was clicked, as the field writes it. Nothing when it cannot stand there. */
  read(clicked: Place, project: Project, circuit: Circuit): Promise<string | undefined>;
  misfit: string;
}

const PLACE: Taking = {
  prompt: "Click a net or a pin in the schematic.",
  suggestions: netNames,
  read: async (clicked, project, circuit) =>
    "pin" in clicked ? clicked.pin : textOf(await lastingPlace(clicked.net, project, circuit)),
  misfit: "",
};
const NET: Taking = {
  prompt: "Click a net in the schematic.",
  suggestions: netNames,
  read: async (clicked, project, circuit) => ("net" in clicked ? clicked.net : netAt(clicked.pin, project, circuit)),
  misfit: "Nothing is connected to this pin.",
};
const PIN: Taking = {
  prompt: "Click a pin in the schematic.",
  suggestions: (project, circuit) => pinsIn(project, circuit).map(({ name }) => name),
  read: async (clicked) => ("pin" in clicked ? clicked.pin : undefined),
  misfit: "This is a net. A current flows into a pin.",
};

interface PlacePropertyProps<T> extends PlaceFieldProps {
  value: Place | null;
  send: Send<T>;
}

/** A net, or a pin such as `U1.3` that stands for its net. It is typed or clicked in the schematic. */
export const PlaceProperty = ({ send, ...rest }: PlacePropertyProps<Place>) => (
  <OptionalPlaceProperty {...rest} send={async (place) => (place ? send(place) : "Enter a net or a pin.")} />
);

function OptionalPlaceProperty({ value, send, ...rest }: PlacePropertyProps<Place | null>) {
  const project = useProject();
  const read = (text: string) => (text && project ? placeFrom(text, project, rest.circuit) : null);
  return <PickedText {...rest} taking={PLACE} value={value ? textOf(value) : ""} send={(text) => send(read(text))} />;
}

interface Ends {
  plus: Place;
  minus: Place | null;
}

/** Between which places something is connected or measured. */
export const EndProperties = ({ circuit, plus, minus, set }: Ends & { circuit: Circuit; set: Send<Partial<Ends>> }) => (
  <>
    <PlaceProperty label="Plus" circuit={circuit} value={plus} send={(next) => set({ plus: next })} />
    <OptionalPlaceProperty
      label="Minus"
      placeholder="0 V"
      circuit={circuit}
      value={minus}
      send={(next) => set({ minus: next })}
    />
  </>
);

type NetPropertyProps = PlaceFieldProps & { value: NetName | null; send: Send<NetName | null> };

export const NetProperty = ({ value, send, ...rest }: NetPropertyProps) => (
  <PickedText {...rest} taking={NET} value={value ?? ""} send={(text) => send(text || null)} />
);

/** The pin that a current flows into. */
export function PinProperty({ send, ...rest }: PlaceFieldProps & { value: string; send: Send<string> }) {
  const project = useProject();
  const read = (text: string) => (project && pinNamed(text, project, rest.circuit)) ?? text;
  return (
    <PickedText
      {...rest}
      taking={PIN}
      send={async (text) => (text ? send(read(text)) : "Enter a pin such as U1.3.")}
    />
  );
}

type PickedTextProps = PlaceFieldProps & { taking: Taking; value: string; send: Send<string> };

function PickedText({ circuit, taking, autoPick = false, ...rest }: PickedTextProps) {
  const id = useId();
  const isAsking = usePlaceRequester() === id;
  const project = useProject();
  const suggestions = useMemo(
    () => (project ? taking.suggestions(project, circuit) : []),
    [project, circuit, taking],
  );
  return (
    <div className="sm-place-field">
      <TextProperty
        {...rest}
        autoFocus={autoPick}
        suggestions={suggestions}
        // A click there answers the question, and not what is typed so far.
        isLeftFor={(next) => !(autoPick && isAsking && isPicture(next))}
        chooser={(onChoose) => (
          <PickButton label={rest.label} {...{ id, isAsking, circuit, taking, autoPick }} onPick={onChoose} />
        )}
      />
    </div>
  );
}

interface PickButtonProps {
  id: string;
  isAsking: boolean;
  label: string;
  circuit: Circuit;
  taking: Taking;
  autoPick: boolean;
  onPick(text: string): void;
}

function PickButton({ id, isAsking, label, circuit, taking, autoPick, onPick }: PickButtonProps) {
  const project = useProject();
  const isActive = useIsActivePane();
  const [refusal, setRefusal] = useState<string>();

  const take = async (clicked: Place) => {
    if (!project) return;
    try {
      const text = await taking.read(clicked, project, circuit);
      setRefusal(text === undefined ? taking.misfit : undefined);
      if (text === undefined) return;
      stopPlaceRequest(id);
      onPick(text);
    } catch (cause) {
      setRefusal(toFailure(cause).message);
    }
  };
  const latestTake = useRef(take);
  useEffect(() => {
    latestTake.current = take;
  });

  const ask = useCallback(() => {
    setRefusal(undefined);
    requestPlace({ owner: id, onPick: (clicked) => void latestTake.current(clicked) });
  }, [id]);
  // Whoever goes on in another view lets go of what they were about to do here.
  useEffect(() => {
    if (isActive && autoPick) ask();
    return () => stopPlaceRequest(id);
  }, [isActive, autoPick, ask, id]);

  return (
    <>
      <IconButton
        icon="select"
        label={`Pick ${label} in the schematic`}
        active={isAsking}
        onClick={() => (isAsking ? stopPlaceRequest(id) : ask())}
        onKeyDown={({ key }) => key === "Escape" && stopPlaceRequest(id)}
      />
      {isAsking && !refusal && <p className="ui-field-hint">{taking.prompt}</p>}
      {isAsking && refusal && (
        <p className="ui-field-error" role="alert">
          {refusal}
        </p>
      )}
    </>
  );
}
