import type { ReactNode } from "react";

import { ModelPreview } from "../../features/viewport";
import type { ShownModel } from "../../shared/contract";

interface BesidePreviewProps {
  /** Nothing when it is gone, because an agent can delete it while the window is open. */
  shown: { model: ShownModel; name: string } | undefined;
  /** Components of a board to light up. */
  lit?: readonly string[] | undefined;
  children: ReactNode;
}

/** What the user chooses on the left side of a window, and how it looks on the right (D129). */
export function BesidePreview({ shown, lit, children }: BesidePreviewProps) {
  return (
    <div className="ap-beside">
      <div className="ap-beside-choice">{children}</div>
      {shown && (
        <figure className="ap-preview">
          <ModelPreview {...shown} lit={lit} />
          <figcaption>{shown.name}</figcaption>
        </figure>
      )}
    </div>
  );
}
