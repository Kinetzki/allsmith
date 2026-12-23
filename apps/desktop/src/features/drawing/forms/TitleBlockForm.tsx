import { useState } from "react";

import type { Drawing, TitleBlock } from "../../../shared/contract";
import { Button, Section, TextInput } from "../../../shared/ui";
import { submit } from "../editor";

const FIELDS: { key: keyof TitleBlock; label: string }[] = [
  { key: "title", label: "Title" },
  { key: "number", label: "Number" },
  { key: "revision", label: "Revision" },
  { key: "author", label: "Author" },
  { key: "date", label: "Date" },
  { key: "material", label: "Material" },
];

export function TitleBlockForm({ drawing }: { drawing: Drawing }) {
  const [draft, setDraft] = useState(drawing.title_block);
  const isChanged = FIELDS.some(({ key }) => draft[key] !== drawing.title_block[key]);
  return (
    <Section title="Title block">
      <form
        className="dw-form"
        onSubmit={(event) => {
          event.preventDefault();
          void submit({ type: "set_title_block", drawing: drawing.id, title_block: draft });
        }}
      >
        {FIELDS.map(({ key, label }) => (
          <TextInput key={key} label={label} value={draft[key]} onChange={(value) => setDraft({ ...draft, [key]: value })} />
        ))}
        <div className="dw-buttons">
          <Button type="submit" variant="primary" disabled={!isChanged}>
            Apply
          </Button>
          {isChanged && <Button onClick={() => setDraft(drawing.title_block)}>Reset</Button>}
        </div>
      </form>
    </Section>
  );
}
