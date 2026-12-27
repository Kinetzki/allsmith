import { useMemo, useState } from "react";

import type { Measured, Runs } from "../../../shared/contract";
import { type ShownRun, runsIn, type SweptValues, sweptIn } from "./runs";

/** The runs of a simulation that has several, and the one that stands out in every picture. */
export interface Several {
  /** What differs from one to the next, such as `R1`. */
  name: string;
  runs: ShownRun[];
  /** Nothing for tolerances. */
  swept: SweptValues | undefined;
  /** What the pointer is at, or else what was clicked last. */
  chosen: number | undefined;
  clicked: number | undefined;
  onHover(run: number | undefined): void;
  /** Lets go of it when it was clicked before. */
  onClick(run: number): void;
}

export function useSeveral(runs: Runs | undefined, measurements: Measured[]): Several | undefined {
  const [clicked, setClicked] = useState<number>();
  const [hovered, setHovered] = useState<number>();
  const known = useMemo(
    () => runs && { runs: runsIn(runs, measurements), swept: sweptIn(runs), name: nameOf(runs) },
    [runs, measurements],
  );
  return useMemo(() => {
    if (!known) return undefined;
    // Another simulation of the test setup can have fewer of them.
    const isThere = (run: number | undefined) => known.runs.some((one) => one.run === run);
    return {
      ...known,
      chosen: [hovered, clicked].find(isThere),
      clicked: isThere(clicked) ? clicked : undefined,
      onHover: setHovered,
      onClick: (run) => setClicked((before) => (before === run ? undefined : run)),
    };
  }, [known, hovered, clicked]);
}

function nameOf({ name, tolerances }: Runs): string {
  if (tolerances || !name) return "Run";
  return name === "temperature" ? "Temperature" : name;
}
