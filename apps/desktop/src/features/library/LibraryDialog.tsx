import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react";

import type { ImportedParts, LeftOut } from "../../shared/contract";
import { backend } from "../../shared/ipc/backend";
import type { Failure } from "../../shared/ipc/failure";
import { OWN } from "../../shared/model/libraryNames";
import type { PartRequest } from "../../shared/state/partRequest";
import { useReply } from "../../shared/state/useReply";
import { Button, Dialog, ErrorNote, SkippedFiles } from "../../shared/ui";
import { namesInWords } from "../../shared/units/count";
import { ImportButton } from "./ImportButton";
import { PartView } from "./PartView";
import { optionId, ResultList } from "./ResultList";
import { useSearch } from "./useSearch";

/** How the arrow keys walk through the results. */
const STEPS: Record<string, number> = { ArrowUp: -1, ArrowDown: 1 };

/** Finds a symbol or footprint in the library, shows it, and hands it to whoever asked for one. */
export function LibraryDialog({ kind, text: first, answer, onLeftOut }: PartRequest & { onLeftOut(leftOut: LeftOut[]): void }) {
  const list = useId();
  const field = useRef<HTMLInputElement>(null);
  const [text, setText] = useState(first);
  const [imported, setImported] = useState<{ count: number; words?: string; failure?: Failure }>({ count: 0 });
  const { text: found, entries, total, isCurrent, failure, more } = useSearch(kind, text, imported.count);
  const own = useReply("own", backend.library.own);
  const [walk, setWalk] = useState({ found, position: 0 });
  /** The user wants the part, also when it is still on its way. */
  const [isTaking, setTaking] = useState(false);

  // Other results begin at the first one again.
  const position = walk.found === found ? walk.position : 0;
  const name = entries[position]?.name;
  const part = useReply(name, (wanted) => backend.library.item(kind, wanted));
  const picture = useReply(name, (wanted) => backend.library.scene(kind, wanted, 1, 0, false));
  const shape = useReply(kind === "footprint" ? name : undefined, backend.library.shape);
  const shown = isCurrent && part?.question === name ? part : undefined;
  const item = shown?.value;
  const hasNothing = isCurrent ? !name || shown?.failure !== undefined : failure !== undefined;

  useEffect(() => {
    if (!isTaking) return;
    if (name && item) answer({ name, item });
    else if (hasNothing) setTaking(false);
  });

  const moveTo = (next: number) => {
    const last = entries.length - 1;
    setWalk({ found, position: Math.max(0, Math.min(next, last)) });
    if (next >= last) void more();
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const step = STEPS[event.key];
    if (step) moveTo(position + step);
    else if (event.key === "Enter") setTaking(true);
    else return;
    event.preventDefault();
  };

  const isSymbol = kind === "symbol";
  const onImported = (parts: ImportedParts) => {
    setImported(({ count }) => ({ count: count + 1, words: importedWords(parts) }));
    const [name, ...others] = isSymbol ? parts.symbols : parts.footprints;
    if (name) setText(others.length === 0 ? name : OWN);
    field.current?.focus();
  };
  const close = () => answer(undefined);
  return (
    <Dialog
      title={isSymbol ? "Symbols" : "Footprints"}
      width="wide"
      onCancel={close}
      actions={
        <>
          <ImportButton
            {...{ onImported, onLeftOut }}
            onFailure={(reason) => setImported(({ count }) => ({ count, ...(reason && { failure: reason }) }))}
          />
          <Button onClick={close}>Cancel</Button>
          <Button variant="primary" disabled={!item} onClick={() => setTaking(true)}>
            {isSymbol ? "Place" : "Choose"}
          </Button>
        </>
      }
    >
      <div className="lb-window">
        <div className="lb-search">
          <input
            ref={field}
            data-autofocus
            className="ui-text-input"
            type="text"
            role="combobox"
            aria-label="Search"
            aria-expanded="true"
            aria-controls={list}
            aria-activedescendant={name && optionId(list, position)}
            autoComplete="off"
            spellCheck={false}
            placeholder={isSymbol ? "Name, value or description" : "Name or description"}
            value={text}
            onChange={(event) => {
              setText(event.currentTarget.value);
              setTaking(false);
            }}
            onKeyDown={onKeyDown}
          />
          <ResultList
            {...{ kind, entries, position }}
            id={list}
            onMove={moveTo}
            onTake={() => setTaking(true)}
            onEnd={() => void more()}
          />
          {failure ? (
            <ErrorNote>{failure.message}</ErrorNote>
          ) : (
            <p className="lb-count" role="status">
              {isCurrent && (total === 0 ? "Nothing fits these words." : `${total.toLocaleString("en")} found`)}
            </p>
          )}
          {imported.words && <p>{imported.words}</p>}
          {imported.failure && <ErrorNote>{imported.failure.message}</ErrorNote>}
          {own?.value && <SkippedFiles skipped={own.value.skipped} />}
          {own?.failure && <ErrorNote>Your own library cannot be used. {own.failure.message}</ErrorNote>}
        </div>
        <PartView part={name ? part : undefined} picture={picture} shape={shape} />
      </div>
    </Dialog>
  );
}

/** What a file brought. It can have been the other kind than the one that is wanted here. */
function importedWords({ symbols, footprints }: ImportedParts): string {
  const noun = symbols.length > 0 ? "symbol" : "footprint";
  const names = [...symbols, ...footprints];
  return names.length === 1
    ? `The ${noun} ${names[0]} is in the project now.`
    : `${names.length} ${noun}s are in the project now: ${namesInWords(names)}.`;
}
