import { useState } from "react";

import type { Circuit, SavedSetup, TestSetup } from "../../../shared/contract";
import { Button } from "../../../shared/ui";
import { correctorOf } from "../setup/corrections";
import type { Finished } from "./useResults";

interface MissingCurrentProps {
  /** Such as `U1.3`. */
  pin: string;
  circuit: Circuit;
  saved: SavedSetup;
  result: Finished;
}

/** Why there is no current into a pin, and a way to have it recorded. Only those of a list are (A312). */
export function MissingCurrent({ pin, circuit, saved, result }: MissingCurrentProps) {
  const [isSent, setSent] = useState(false);
  const [refusal, setRefusal] = useState<string>();
  const leftOut = result.rests_on.left_out.find(({ reference }) => pin.startsWith(`${reference}.`));
  if (leftOut) return <p className="sm-reason">{leftOut.reference} is left out of the simulation.</p>;
  if (saved.setup.currents.includes(pin)) return <p className="sm-reason">It is recorded from the next run on.</p>;
  const record = async () => {
    setSent(true);
    const correct = correctorOf(circuit.id, saved.id);
    const recorded = (latest: TestSetup) => ({ ...latest, currents: [...latest.currents, pin] });
    setRefusal(await correct(recorded, "Add recorded current"));
    setSent(false);
  };
  return (
    <div className="sm-reason">
      <p>{refusal ?? "It was not recorded."}</p>
      <Button disabled={isSent} onClick={() => void record()}>
        Record it
      </Button>
    </div>
  );
}
