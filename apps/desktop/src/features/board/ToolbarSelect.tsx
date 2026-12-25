import type { ReactNode } from "react";

import type { Option } from "../../shared/ui";

interface ToolbarSelectProps<T extends string> {
  label: string;
  value: T;
  options: readonly Option<T>[];
  onChange(value: T): void;
  title?: string;
  /** Before the choice, such as its colour. */
  mark?: ReactNode;
}

/** A choice between the tools. It gives the focus back, because keys mean nothing to the board as long as it has it. */
export function ToolbarSelect<T extends string>({ label, value, options, onChange, title, mark }: ToolbarSelectProps<T>) {
  return (
    <label className="bd-choice" title={title}>
      <span>{label}</span>
      <span className="bd-chosen">
        {mark}
        <select
          value={value}
          onChange={({ currentTarget }) => {
            const chosen = options.find((option) => option.value === currentTarget.value);
            currentTarget.blur();
            if (chosen) onChange(chosen.value);
          }}
        >
          {options.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
      </span>
    </label>
  );
}
