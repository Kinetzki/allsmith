import { createContext, useContext } from "react";

import type { ComponentId, NetName } from "../contract";
import type { IconName } from "../icons/paths";
import { Button } from "../ui";

export type Sought = { component: ComponentId } | { net: NetName };

/** The other document about the same components and nets: the board of a circuit, or the circuit of a board. */
export interface Counterpart {
  /** Such as `Show on the board`. */
  label: string;
  icon: IconName;
  /** Leads there. Nothing for what the other document cannot show. */
  wayTo(sought: Sought): (() => void) | undefined;
}

/** Nothing for a document that has none. */
export const CounterpartContext = createContext<Counterpart | undefined>(undefined);

export function CounterpartButton({ sought }: { sought: Sought }) {
  const counterpart = useContext(CounterpartContext);
  const go = counterpart?.wayTo(sought);
  if (!counterpart || !go) return null;
  return (
    <Button icon={counterpart.icon} onClick={go}>
      {counterpart.label}
    </Button>
  );
}
