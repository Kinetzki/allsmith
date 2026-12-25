import { useState } from "react";

import type { Component } from "../../../shared/contract";
import { compareNames } from "../../../shared/flat/listing";
import { LONGEST_TEXT } from "../../../shared/model/limits";
import { ErrorNote, IconButton, TextProperty } from "../../../shared/ui";
import { NewField } from "./NewField";

interface FieldListProps {
  fields: Component["fields"];
  /** `null` takes a field away. Resolves to the reason when it is refused. */
  send(changed: Record<string, string | null>, label: string): Promise<string | undefined>;
}

/** The manufacturer, a part number and whatever else the bill of materials needs. */
export function FieldList({ fields, send }: FieldListProps) {
  const [refusal, setRefusal] = useState<string>();
  const names = Object.keys(fields).toSorted(compareNames);
  return (
    <>
      <h4>Fields</h4>
      {names.map((name) => (
        <div key={name} className="ci-field">
          <TextProperty
            label={name}
            value={fields[name] ?? ""}
            maxLength={LONGEST_TEXT}
            send={(value) => send({ [name]: value }, "Change field")}
          />
          <IconButton
            icon="delete"
            label={`Delete ${name}`}
            onClick={async () => setRefusal(await send({ [name]: null }, "Delete field"))}
          />
        </div>
      ))}
      {refusal && <ErrorNote>{refusal}</ErrorNote>}
      <NewField taken={names} send={(name, value) => send({ [name]: value }, "Add field")} />
    </>
  );
}
