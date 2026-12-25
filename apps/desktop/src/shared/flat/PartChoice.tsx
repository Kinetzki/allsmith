import type { LibraryRef } from "../contract";
import { Button } from "../ui";

/** What was taken from the library to be placed, and a way back to it. */
export const PartChoice = ({ name, onChoose }: { name: LibraryRef | undefined; onChoose(): void }) => (
  <div className="fl-choice">
    {name && <strong>{name}</strong>}
    <Button onClick={onChoose}>Choose…</Button>
  </div>
);
