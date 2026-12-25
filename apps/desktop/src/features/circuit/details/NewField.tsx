import { useState } from "react";

import { LONGEST_NAME, LONGEST_TEXT } from "../../../shared/model/limits";
import { IconButton } from "../../../shared/ui";

interface NewFieldProps {
  /** Names that are in use. */
  taken: string[];
  /** Resolves to the reason when it is refused. */
  send(name: string, value: string): Promise<string | undefined>;
}

export function NewField({ taken, send }: NewFieldProps) {
  const [name, setName] = useState("");
  const [value, setValue] = useState("");
  const [refusal, setRefusal] = useState<string>();
  const [isSent, setSent] = useState(false);

  const add = async () => {
    const wanted = name.trim();
    if (isSent) return;
    if (!wanted) return setRefusal("Enter a name for the field.");
    if (taken.includes(wanted)) return setRefusal("There is a field with this name already.");
    setSent(true);
    const reason = await send(wanted, value.trim());
    setSent(false);
    setRefusal(reason);
    if (reason !== undefined) return;
    setName("");
    setValue("");
  };

  const common = { className: "ui-text-input", type: "text", autoComplete: "off", spellCheck: false };
  return (
    <form
      className="ci-new-field"
      onSubmit={(event) => {
        event.preventDefault();
        void add();
      }}
    >
      <input
        {...common}
        aria-label="Name of a new field"
        placeholder="New field"
        maxLength={LONGEST_NAME}
        value={name}
        onChange={(event) => setName(event.currentTarget.value)}
      />
      <input
        {...common}
        aria-label="Value of a new field"
        placeholder="Value"
        maxLength={LONGEST_TEXT}
        value={value}
        onChange={(event) => setValue(event.currentTarget.value)}
      />
      <IconButton type="submit" icon="insert" label="Add field" />
      {refusal && (
        <p className="ui-field-error" role="alert">
          {refusal}
        </p>
      )}
    </form>
  );
}
