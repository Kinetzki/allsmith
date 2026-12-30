import type { Drawing, DrawingView, PartNumber } from "../../../shared/contract";
import { Button, Section } from "../../../shared/ui";
import { submit } from "../editor";
import { editView } from "../model/commands";

interface PartNumberDetailsProps {
  drawing: Drawing;
  view: DrawingView;
  part: PartNumber;
}

export function PartNumberDetails({ drawing, view, part: { number, name, instance } }: PartNumberDetailsProps) {
  const { [instance]: place, ...others } = view.part_numbers ?? {};
  return (
    <Section title="Part number">
      <div className="dw-form">
        <p>
          {number}: {name}
        </p>
        <p>
          The bill of materials and the parts list have the same number. The settings of the view {view.name} show and
          hide its numbers.
        </p>
        {place && (
          <div className="dw-buttons">
            <Button onClick={() => void submit(editView(drawing, { ...view, part_numbers: others }))}>
              Find a place for it
            </Button>
          </div>
        )}
      </div>
    </Section>
  );
}
