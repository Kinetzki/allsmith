import { useState } from "react";

import type { Command, Drawing, ProjectionAngle, Sheet } from "../../../shared/contract";
import { Button, Checkbox, Section, Select, TextInput } from "../../../shared/ui";
import { commit, submit } from "../editor";
import { formatScale, PAPERS, paperOf, parseScale, SCALES } from "../model/sheets";
import { showsAssembly } from "../model/subjects";

const ANGLES: { value: ProjectionAngle; label: string }[] = [
  { value: "first", label: "First angle (ISO)" },
  { value: "third", label: "Third angle (ASME)" },
];

const OTHER = "other";

export function SheetForm({ drawing }: { drawing: Drawing }) {
  const { sheet, views, parts_list: isListed = false } = drawing;
  const [scale, setScale] = useState(formatScale(sheet.scale));
  const parsed = parseScale(scale);
  const changed = (part: Partial<Sheet>): Command => ({ type: "set_sheet", drawing: drawing.id, sheet: { ...sheet, ...part } });
  const isUsual = SCALES.some((usual) => formatScale(usual) === formatScale(sheet.scale));
  const [isTyping, setTyping] = useState(!isUsual);
  return (
    <Section title="Sheet">
      <form
        className="dw-form"
        onSubmit={(event) => {
          event.preventDefault();
          if (parsed) void submit(changed({ scale: parsed }));
        }}
      >
        <Select
          label="Size"
          value={paperOf(sheet)?.name ?? `${sheet.width} × ${sheet.height} mm`}
          options={[
            ...PAPERS.map(({ name }) => ({ value: name, label: name })),
            ...(paperOf(sheet) ? [] : [{ value: `${sheet.width} × ${sheet.height} mm`, label: `${sheet.width} × ${sheet.height} mm` }]),
          ]}
          onChange={(name) => {
            const paper = PAPERS.find((candidate) => candidate.name === name);
            if (paper) void commit(changed({ width: paper.width, height: paper.height }));
          }}
        />
        <Select
          label="Scale"
          value={isTyping ? OTHER : formatScale(sheet.scale)}
          options={[
            ...SCALES.map((usual) => ({ value: formatScale(usual), label: formatScale(usual) })),
            { value: OTHER, label: "Other…" },
          ]}
          onChange={(text) => {
            setTyping(text === OTHER);
            const chosen = parseScale(text);
            if (chosen) void commit(changed({ scale: chosen }));
          }}
        />
        {isTyping && (
          <>
            <TextInput
              label="Other scale"
              value={scale}
              onChange={setScale}
              hint="Paper to model, such as 1:3."
              {...(parsed ? {} : { error: "Enter a ratio such as 1:3." })}
            />
            <div className="dw-buttons">
              <Button type="submit" disabled={!parsed || parsed === sheet.scale}>
                Set scale
              </Button>
            </div>
          </>
        )}
        <Select<ProjectionAngle>
          label="Projection"
          value={sheet.projection}
          options={ANGLES}
          onChange={(projection) => void commit(changed({ projection }))}
        />
        {(isListed || views.some(({ id }) => showsAssembly(drawing, id))) && (
          <Checkbox
            label="Parts list above the title block"
            value={isListed}
            onChange={(shown) => void commit({ type: "set_parts_list", drawing: drawing.id, shown })}
          />
        )}
      </form>
    </Section>
  );
}
