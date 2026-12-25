import type { ReactNode } from "react";

/** Switches off all fields and buttons in it for as long as something keeps them from being used. */
export const LockedWhen = ({ isLocked, children }: { isLocked: boolean; children: ReactNode }) => (
  <fieldset className="ui-locked-when" disabled={isLocked}>
    {children}
  </fieldset>
);
