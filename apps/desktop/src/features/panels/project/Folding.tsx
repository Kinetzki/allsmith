import type { ReactNode } from "react";

import { onOtherProject } from "../../../shared/state/session";
import { createStore, useStore } from "../../../shared/state/store";
import { IconButton, Section } from "../../../shared/ui";

type Foldable = "symbol" | "footprint" | "simulation_model" | "number";

/** Nobody has touched them yet. */
const AT_FIRST: Record<Foldable, boolean | undefined> = {
  symbol: undefined,
  footprint: undefined,
  simulation_model: undefined,
  number: undefined,
};

/** Outlives the tree, which is made anew with each document that is opened. */
const store = createStore(AT_FIRST);
onOtherProject(() => store.set(AT_FIRST));

export const unfold = (type: Foldable) => store.set({ [type]: true });

interface FoldingProps {
  type: Foldable;
  title: string;
  isOpenAtFirst?: boolean;
  actions?: ReactNode;
  children: ReactNode;
}

/** A list that can be put out of the way. */
export function Folding({ type, title, isOpenAtFirst = false, actions, children }: FoldingProps) {
  const isOpen = useStore(store, (state) => state[type]) ?? isOpenAtFirst;
  return (
    <Section
      title={title}
      actions={
        <span className="pn-folding">
          {actions}
          <IconButton
            icon={isOpen ? "chevron_down" : "chevron_right"}
            label={`${isOpen ? "Hide" : "Show"} ${title.toLowerCase()}`}
            aria-expanded={isOpen}
            onClick={() => store.set({ [type]: !isOpen })}
          />
        </span>
      }
    >
      {isOpen && children}
    </Section>
  );
}
