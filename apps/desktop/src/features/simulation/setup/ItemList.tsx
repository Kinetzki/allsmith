import { type ReactNode, useContext, useRef, useState } from "react";

import type { Circuit, TestSetup } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";
import { DeleteButton, ErrorNote, IconButton, LateRefusals, Section, type Send } from "../../../shared/ui";
import type { Correct } from "./corrections";
import { type Item, type ListName, nameOf, namesIn, type Opened, placeNow, useKeys } from "./items";

const LISTS: Record<ListName, { title: string; noun: string }> = {
  sources: { title: "Sources", noun: "source" },
  loads: { title: "Loads", noun: "load" },
  measurements: { title: "Measurements", noun: "measurement" },
  currents: { title: "Recorded currents", noun: "recorded current" },
};

/** What every part of the form needs. */
export interface FormPart {
  circuit: Circuit;
  setup: TestSetup;
  correct: Correct;
  opened: Opened | undefined;
  onOpen(opened: Opened | undefined): void;
}

interface ItemListProps<L extends ListName> extends FormPart {
  list: L;
  inWords(item: Item<L>): { name: string; summary?: string | undefined };
  /** Asks for what a new one needs. */
  question(add: Send<(latest: TestSetup) => Item<L>>): ReactNode;
  /** Why an item cannot be deleted yet. */
  whyNeeded?(item: Item<L>): string | undefined;
  /** The fields of an item, and where it is in a later test setup. Without them there is nothing to open. */
  children?(
    item: Item<L>,
    change: Send<(latest: Item<L>, all: Item<L>[]) => Item<L>>,
    placeIn: (latest: TestSetup) => number | undefined,
  ): ReactNode;
}

/** Items that are added, opened, changed and deleted one by one. */
export function ItemList<L extends ListName>(props: ItemListProps<L>) {
  const { list, setup, correct, opened, onOpen, inWords, question, whyNeeded, children } = props;
  const [refusal, setRefusal] = useState<string>();
  const tellLate = useContext(LateRefusals);
  const isAdding = useRef(false);
  const { title, noun } = LISTS[list];
  const items = setup[list] as Item<L>[];
  const names = namesIn(setup, list);
  const keys = useKeys(names);
  const open = opened?.list === list ? opened.name : undefined;
  const toggle = (name: string | null) => {
    setRefusal(undefined);
    onOpen(open === name ? undefined : { list, name });
  };

  const send = (verb: string, change: (items: Item<L>[], latest: TestSetup) => Item<L>[]) =>
    correct((latest) => ({ ...latest, [list]: change(latest[list] as Item<L>[], latest) }), `${verb} ${noun}`);
  const add = async (make: (latest: TestSetup) => Item<L>) => {
    if (isAdding.current) return `The ${noun} before is still being added.`;
    isAdding.current = true;
    let name: string | null = null;
    const reason = await send("Add", (before, latest) => {
      const added = make(latest);
      name = nameOf(added);
      return [...before, added];
    });
    isAdding.current = false;
    if (reason === undefined) onOpen({ list, name });
    return reason;
  };
  const placeOf = (name: string) => (latest: TestSetup) => placeNow(name, names, namesIn(latest, list));
  const changeOf = (name: string) => (change: (latest: Item<L>, all: Item<L>[]) => Item<L>) =>
    send("Change", (before, latest) => {
      const place = placeOf(name)(latest);
      return before.map((one, at) => (at === place ? change(one, before) : one));
    });
  const remove = async (item: Item<L>) => {
    const place = placeOf(nameOf(item));
    const without = (before: Item<L>[], latest: TestSetup) => before.filter((_, at) => at !== place(latest));
    setRefusal(whyNeeded?.(item) ?? (await send("Delete", without)));
  };

  return (
    <Section
      title={title}
      actions={<IconButton icon="insert" label={`Add ${noun}`} active={open === null} onClick={() => toggle(null)} />}
    >
      <ul className="sm-items" aria-label={title}>
        {items.map((item, index) => {
          const { name, summary } = inWords(item);
          const isOpen = open === nameOf(item);
          return (
            <li key={keys[index]}>
              <div className="sm-item">
                {children ? (
                  <button type="button" aria-expanded={isOpen} onClick={() => toggle(nameOf(item))}>
                    <Icon name={isOpen ? "chevron_down" : "chevron_right"} size={12} />
                    <span className="sm-item-name">{name}</span>
                    <span className="sm-reason">{summary}</span>
                  </button>
                ) : (
                  <span className="sm-item-name">{name}</span>
                )}
                <DeleteButton label={`Delete ${name}`} onDelete={() => void remove(item)} />
              </div>
              {isOpen && children && (
                <LateRefusals value={(reason) => tellLate(`${name}, ${reason}`)}>
                  <div className="fl-form" role="group" aria-label={name}>
                    {children(item, changeOf(nameOf(item)), placeOf(nameOf(item)))}
                  </div>
                </LateRefusals>
              )}
            </li>
          );
        })}
      </ul>
      {refusal && <ErrorNote>{refusal}</ErrorNote>}
      {open === null && (
        <div
          className="fl-form"
          onKeyDown={(event) => event.key === "Escape" && !event.defaultPrevented && onOpen(undefined)}
        >
          {question(add)}
        </div>
      )}
    </Section>
  );
}
