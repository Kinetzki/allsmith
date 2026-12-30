import type { KeyboardEvent, MouseEvent, ReactNode } from "react";

import type { BoardTool as Wish, DisplayUnits } from "../../../shared/contract";
import { Button, ErrorNote, LengthInput, useAction } from "../../../shared/ui";
import { closeForm } from "../editor";
import type { OpenBoard } from "../model/open";
import { work } from "./work";

/** What each form works on. */
export interface FormProps {
  open: OpenBoard;
  /** What is selected, by the names that the picture gives them. */
  selected: string[];
}

interface WishFormProps {
  open: OpenBoard;
  title: string;
  /** Missing as long as something cannot be read, or has to be selected first. */
  wish: Wish | undefined;
  /** On the button that sends the wish. */
  action: string;
  /** What the wish is about, or what to select. */
  about: string;
  children: ReactNode;
}

/** Asks for the rest of a wish before the app works on the board. It stays open, so that others can be tried. */
export function WishForm({ open, title, wish, action, about, children }: WishFormProps) {
  const { busy, failure, run } = useAction();
  const isReady = !busy && wish !== undefined;
  const closeOnEscape = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    event.preventDefault();
    closeForm();
  };
  return (
    <form
      className="bd-options bd-router"
      aria-label={title}
      onKeyDown={closeOnEscape}
      onSubmit={(event) => {
        event.preventDefault();
        if (isReady) void run(() => work(open, wish));
      }}
    >
      <strong>{title}</strong>
      {children}
      <p>{about}</p>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
      <div className="bd-choices">
        <Button type="submit" variant="primary" disabled={!isReady} onClick={dropSecondClick}>
          {action}
        </Button>
        <Button onClick={closeForm}>Close</Button>
      </div>
    </form>
  );
}

/** After the first half of a double click, the second one would only say that there is nothing left to do. */
function dropSecondClick(event: MouseEvent): void {
  if (event.detail > 1) event.preventDefault();
}

/** `null` for an empty field, and nothing for one that cannot be read. */
export type Typed = number | null | undefined;

interface OptionalLengthProps {
  label: string;
  units: DisplayUnits;
  value: Typed;
  onChange(next: Typed): void;
  /** What holds as long as the field is empty. */
  without: string;
  hint?: string;
  error?: string | undefined;
}

export const OptionalLength = ({ value, onChange, without, ...rest }: OptionalLengthProps) => (
  <LengthInput {...rest} value={value ?? undefined} onChange={onChange} onEmpty={() => onChange(null)} placeholder={without} />
);
