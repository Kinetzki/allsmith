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
  disabled?: boolean;
}

/** For a choice that means nothing at the moment, with the reason. */
export type Rest = Pick<ToolbarSelectProps<string>, "disabled" | "title"> | false;

/** A choice between the tools. It gives the focus back, because keys mean nothing to the board as long as it has it. */
export function ToolbarSelect<T extends string>(props: ToolbarSelectProps<T>) {
  const { label, value, options, onChange, title, mark, disabled } = props;
  return (
    <label className="bd-choice" title={title}>
      <span>{label}</span>
      <span className="bd-chosen">
        {mark}
        <select
          value={value}
          disabled={disabled}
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
