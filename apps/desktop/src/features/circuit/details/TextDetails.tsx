import type { PageText } from "../../../shared/contract";
import { LONGEST_TEXT } from "../../../shared/model/limits";
import { Facts, LengthProperty, TextProperty } from "../../../shared/ui";
import { correctExactly } from "../corrections";
import { drawnAnew } from "../model/edits";
import type { OpenPage } from "../model/open";
import { resized } from "../model/texts";

export function TextDetails({ open, text }: { open: OpenPage; text: PageText }) {
  const { project, circuit, page } = open;
  const send = (changed: PageText, label: string) =>
    correctExactly(circuit.id, [drawnAnew(page, { texts: [changed] })], label);
  return (
    <div className="fl-form">
      <TextProperty
        label="Text"
        value={text.text}
        hint="Shift+Enter begins a new line."
        maxLength={LONGEST_TEXT}
        hasLines
        // An empty one would stay on the page without anybody seeing it.
        send={async (words) => (words ? send({ ...text, text: words }, "Change text") : "Enter a text, or delete it.")}
      />
      <LengthProperty
        label="Size"
        value={text.place.style.size[1]}
        units={project.units}
        send={(height) => send(resized(text, height), "Change text size")}
      />
      <Facts facts={[["Page", page.name]]} />
    </div>
  );
}
