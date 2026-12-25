import type { Circuit, Component, Page } from "../../../shared/contract";

/** Those with a unit on the page. */
export const componentsOn = ({ components }: Circuit, { id }: Page): Component[] =>
  components.filter(({ units }) => units.some(({ page }) => page === id));

/** Whether nothing of the component stands on another page, so that it goes with this one (A203). */
export const isOnlyOn = ({ units }: Component, { id }: Page): boolean => units.every(({ page }) => page === id);
