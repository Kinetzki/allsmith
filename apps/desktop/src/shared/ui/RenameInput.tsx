import { useState } from "react";

import { LONGEST_NAME } from "../model/limits";

/** Gives the new name, or null when it stays. */
export function RenameInput({ name, onDone }: { name: string; onDone(name: string | null): void }) {
  const [text, setText] = useState(name);
  const finish = () => onDone(text.trim() && text.trim() !== name ? text.trim() : null);
  return (
    <input
      className="ui-text-input"
      aria-label={`New name for ${name}`}
      autoFocus
      spellCheck={false}
      maxLength={LONGEST_NAME}
      value={text}
      onFocus={(event) => event.currentTarget.select()}
      onChange={(event) => setText(event.currentTarget.value)}
      onBlur={finish}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === "Enter") finish();
        if (event.key === "Escape") onDone(null);
      }}
    />
  );
}
