import "./boxes.css";

import type { Project, ShownModel } from "../contract";
import { endTask, startTask, useTask } from "../state/workspace";
import { Button, ErrorNote, IconButton, Section } from "../ui";
import { countsInWords } from "../units/count";
import { BoxedList } from "./BoxedList";
import { useBoxes } from "./useBoxes";
import { UseSimilar } from "./UseSimilar";

const TITLE = "Missing 3D shapes";

interface BoxesLineProps {
  model: ShownModel;
  /** Brings the place into view where the list is. */
  onOpen?(): void;
}

/** Says how much of a model is not shown as it is, and leads to the list. */
export function BoxesLine({ model, onOpen }: BoxesLineProps) {
  const { components, failure } = useBoxes(model);
  const isOpen = useTask().type === "boxed_components";
  if (components.length === 0 && !failure) return null;
  const loading = components.filter(({ is_loading }) => is_loading).length;
  const similar = components.filter(({ is_similar }) => is_similar).length;
  const texts = [
    stillLoading(loading),
    withoutShape(components.length - loading - similar),
    withSimilar(similar),
    failure && NOT_REFRESHED,
  ];
  return (
    <div className="bx-line">
      <p>{texts.filter(Boolean).join(" ")}</p>
      <Button
        variant="quiet"
        aria-pressed={isOpen}
        onClick={() => {
          if (isOpen) return endTask();
          startTask({ type: "boxed_components" });
          onOpen?.();
        }}
      >
        Show the list
      </Button>
    </div>
  );
}

const NOT_REFRESHED = "The list of missing 3D shapes could not be refreshed.";

const withoutShape = (amount: number) =>
  amount > 0 && `${countsInWords([[amount, "component"]])} ${amount === 1 ? "has" : "have"} no 3D shape.`;

const withSimilar = (amount: number) =>
  amount > 0 && `${countsInWords([[amount, "component"]])} ${amount === 1 ? "has" : "have"} the 3D shape of a similar part.`;

const stillLoading = (amount: number) =>
  amount > 0 &&
  `The 3D ${amount === 1 ? "shape" : "shapes"} of ${countsInWords([[amount, "component"]])} ${amount === 1 ? "is" : "are"} still loading.`;

export function BoxesPanel({ project, model }: { project: Project; model: ShownModel }) {
  const { components, failure } = useBoxes(model);
  return (
    <Section title={TITLE} actions={<IconButton icon="close" label="Close the list" onClick={endTask} />}>
      {failure && <ErrorNote>{NOT_REFRESHED} {failure.message}</ErrorNote>}
      {components.length === 0 && !failure && <p className="ui-empty">All components are shown with their own 3D shapes.</p>}
      <UseSimilar project={project} model={model} boxes={components} />
      <BoxedList project={project} model={model} boxes={components} />
    </Section>
  );
}
