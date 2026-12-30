import { type KeyboardEvent, type ReactNode, useId, useRef, useState } from "react";

import { offered, type Word, wordAt } from "../formula/offering";
import type { Numbers } from "../formula/workOut";
import { trimmed } from "../units/length";

interface Offer {
  /** Whether names are in sight, below the input. */
  isOpen: boolean;
  /** For the input. */
  props: object;
  list: ReactNode;
  /** Takes the keys that choose from the list, which the input then leaves alone. */
  onKeyDown(event: KeyboardEvent<HTMLInputElement>): void;
  /** To be called with every change of the text. Nothing is offered without the place where a formula begins. */
  look(input: HTMLInputElement, start: number | undefined): void;
  close(): void;
}

/** Offers the numbers of the project while a formula is typed. The one that is chosen takes the place of the word. */
export function useOfferedNames(numbers: Numbers, onText: (text: string) => void): Offer {
  const id = useId();
  const field = useRef<HTMLInputElement>(null);
  const [word, setWord] = useState<Word>();
  const [active, setActive] = useState(-1);
  const names = word ? offered(numbers, word) : [];
  const chosen = names[active];

  const look = (input: HTMLInputElement, start: number | undefined) => {
    field.current = input;
    setWord(start === undefined ? undefined : wordAt(input.value, start, input.selectionStart ?? input.value.length));
    setActive(-1);
  };
  const close = () => setWord(undefined);

  const take = (name: string) => {
    const input = field.current;
    if (!word || !input) return;
    const end = word.from + name.length;
    // Written into the input itself, or else the caret would jump to the end of the text.
    input.value = `${input.value.slice(0, word.from)}${name}${input.value.slice(word.to)}`;
    input.setSelectionRange(end, end);
    onText(input.value);
    close();
  };

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (names.length === 0) return;
    if (event.key === "ArrowDown") setActive((active + 1) % names.length);
    else if (event.key === "ArrowUp") setActive((active <= 0 ? names.length : active) - 1);
    else if (event.key === "Escape") close();
    else if ((event.key === "Enter" || event.key === "Tab") && chosen) take(chosen.name);
    else return;
    event.preventDefault();
    event.stopPropagation();
  };

  const optionId = (index: number) => `${id}-${index}`;
  const isOpen = names.length > 0;
  return {
    isOpen,
    props: {
      "aria-autocomplete": "list",
      ...(isOpen && { "aria-controls": id }),
      ...(chosen && { "aria-activedescendant": optionId(active) }),
    },
    list: isOpen && (
      <ul id={id} className="ui-names" role="listbox" aria-label="Numbers">
        {names.map(({ name, value }, index) => (
          <li
            key={name}
            id={optionId(index)}
            role="option"
            aria-selected={index === active}
            // The input keeps the focus.
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => take(name)}
          >
            <span>{name}</span>
            <span>{trimmed(value, 4)}</span>
          </li>
        ))}
      </ul>
    ),
    onKeyDown,
    look,
    close,
  };
}
