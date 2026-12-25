import { useEffect, useRef } from "react";

import { Button } from "../../shared/ui";
import type { SupplyKind } from "./model/supplies";
import type { Supplying } from "./tools/supply";

interface SupplyPaletteProps {
  state: Supplying;
  /** The ones that are needed most. */
  kinds: SupplyKind[];
  onChoose(kind: SupplyKind): void;
  onMore(): void;
}

/** Supply symbols at one click, and the way to all others. */
export function SupplyPalette({ state, kinds, onChoose, onMore }: SupplyPaletteProps) {
  const palette = useRef<HTMLDivElement>(null);
  const { kind: chosen } = state;
  const isKnown = !chosen || kinds.some(({ net }) => net === chosen.net);
  useEffect(() => {
    if (!state.kind) palette.current?.querySelector("button")?.focus();
  }, [state]);
  return (
    <div ref={palette} className="ci-choices" role="group" aria-label="Supply symbols">
      {(isKnown ? kinds : [...kinds, chosen]).map((kind) => (
        <Button
          key={kind.net}
          className="ci-name"
          title={kind.net}
          aria-pressed={kind.net === chosen?.net}
          onClick={() => onChoose(kind)}
        >
          <span>{kind.net}</span>
        </Button>
      ))}
      <Button onClick={onMore}>More…</Button>
    </div>
  );
}
