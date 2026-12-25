import type { Component } from "../../../shared/contract";
import { commonTo } from "../../../shared/model/commonTo";
import { LONGEST_TEXT } from "../../../shared/model/limits";
import { TextProperty } from "../../../shared/ui";
import { correct } from "../corrections";
import type { OpenPage } from "../model/open";
import { FootprintProperty } from "./FootprintProperty";

/** What several components can get at once. */
export function SeveralComponents({ open, components }: { open: OpenPage; components: Component[] }) {
  const setValue = (value: string) => {
    const steps = components.map(({ id }) => ({ type: "change_component", component: id, value }) as const);
    return correct(open.circuit.id, steps, "Change value");
  };
  return (
    <div className="fl-details">
      <h3>{components.length === 2 ? "Both components" : `All ${components.length} components`}</h3>
      <div className="fl-form">
        <TextProperty
          label="Value"
          value={commonTo(components.map(({ value }) => value))}
          maxLength={LONGEST_TEXT}
          send={setValue}
        />
        <FootprintProperty open={open} components={components} />
      </div>
    </div>
  );
}
