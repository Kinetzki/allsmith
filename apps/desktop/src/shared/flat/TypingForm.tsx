import { type KeyboardEvent, useEffect, useRef } from "react";

import { LONGEST_TEXT } from "../model/limits";
import { TextInput, type TextInputProps } from "../ui";

interface TypingFormProps extends Pick<TextInputProps, "label" | "hint" | "suggestions" | "hasLines"> {
  /** A new object whenever the user turns to this again, even if nothing is typed. */
  state: { typed: string };
  onType(typed: string): void;
  onEscape(): void;
}

/** Asks for the words that a tool places. They follow the pointer while they are typed. */
export function TypingForm({ state, onType, onEscape, ...rest }: TypingFormProps) {
  const form = useRef<HTMLDivElement>(null);
  const field = () => form.current?.querySelector<HTMLElement>("input, textarea");
  useEffect(() => {
    if (!state.typed) field()?.focus();
  }, [state]);

  const onKeyDown = (event: KeyboardEvent) => {
    const isDone = event.key === "Enter" && !event.shiftKey;
    if (event.key !== "Escape" && !isDone) return;
    event.preventDefault();
    event.stopPropagation();
    if (!isDone) onEscape();
    // The keys of the tool work as soon as nothing is typed any more.
    else if (state.typed.trim()) field()?.blur();
  };

  return (
    <div ref={form} className="fl-typing" onKeyDown={onKeyDown}>
      <TextInput {...rest} value={state.typed} onChange={onType} maxLength={LONGEST_TEXT} />
    </div>
  );
}
