import { type KeyboardEvent, type ReactNode, useId } from "react";

interface Tab<T extends string> {
  name: T;
  title: ReactNode;
  /** For screen readers, when the title shows more than words. */
  label?: string | undefined;
  content: ReactNode;
}

interface TabsProps<T extends string> {
  accessibleName: string;
  open: T;
  onOpen(name: T): void;
  tabs: readonly Tab<T>[];
  className?: string;
}

/** Shows one of several contents. The others keep what was typed in them. */
export function Tabs<T extends string>({ accessibleName, open, onOpen, tabs, className }: TabsProps<T>) {
  const id = useId();
  return (
    <div className={className}>
      <div className="ui-tabs" role="tablist" aria-label={accessibleName} onKeyDown={changeWithArrows}>
        {tabs.map(({ name, title, label }) => (
          <button
            key={name}
            type="button"
            role="tab"
            id={`${id}-${name}`}
            aria-label={label}
            aria-controls={`${id}-${name}-panel`}
            aria-selected={open === name}
            tabIndex={open === name ? 0 : -1}
            onClick={() => onOpen(name)}
          >
            {title}
          </button>
        ))}
      </div>
      {tabs.map(({ name, content }) => (
        <div
          key={name}
          role="tabpanel"
          id={`${id}-${name}-panel`}
          aria-labelledby={`${id}-${name}`}
          hidden={open !== name}
        >
          {content}
        </div>
      ))}
    </div>
  );
}

const STEPS: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1 };

/** Goes to the next tab, and from the last one to the first. */
function changeWithArrows({ key, currentTarget }: KeyboardEvent<HTMLElement>): void {
  const step = STEPS[key];
  if (!step) return;
  const tabs = [...currentTarget.querySelectorAll<HTMLElement>("[role=tab]")];
  const current = tabs.findIndex((tab) => tab.getAttribute("aria-selected") === "true");
  const next = tabs.at((current + step) % tabs.length);
  next?.focus();
  next?.click();
}
