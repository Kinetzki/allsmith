import type { ReactNode } from "react";

/**
 * Says that the app is still at work, usually on a board. Most work takes only a moment, so that it appears late and
 * does not flicker after every change.
 */
export function Settling({ children = "Updating copper areas and checks…" }: { children?: ReactNode }) {
  return (
    <p className="ui-settling" role="status">
      {children}
    </p>
  );
}
