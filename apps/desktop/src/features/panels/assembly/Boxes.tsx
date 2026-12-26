import type { Assembly, AssemblyId, Project } from "../../../shared/contract";
import { endTask, startTask, useTask } from "../../../shared/state/workspace";
import { Button, ErrorNote, IconButton, Section } from "../../../shared/ui";
import { countsInWords } from "../../../shared/units/count";
import { useBoxes } from "./boxedComponents";
import { BoxedList } from "./BoxedList";

const TITLE = "Shown as boxes";

/** Says how much of an assembly is not shown as it is, and leads to the list. */
export function BoxesLine({ assembly }: { assembly: AssemblyId }) {
  const { components, failure } = useBoxes(assembly);
  const isOpen = useTask().type === "boxed_components";
  if (components.length === 0 && !failure) return null;
  const loading = components.filter(({ is_loading }) => is_loading).length;
  const texts = [stillLoading(loading), withoutShape(components.length - loading), failure && NOT_REFRESHED];
  return (
    <div className="pn-boxes">
      <p>{texts.filter(Boolean).join(" ")}</p>
      <Button
        variant="quiet"
        aria-pressed={isOpen}
        onClick={() => (isOpen ? endTask() : startTask({ type: "boxed_components" }))}
      >
        Show the list
      </Button>
    </div>
  );
}

const NOT_REFRESHED = "The list of boxes could not be refreshed.";

const withoutShape = (amount: number) =>
  amount > 0 && `${countsInWords([[amount, "component"]])} ${amount === 1 ? "has" : "have"} no 3D shape.`;

const stillLoading = (amount: number) =>
  amount > 0 &&
  `The 3D ${amount === 1 ? "shape" : "shapes"} of ${countsInWords([[amount, "component"]])} ${amount === 1 ? "is" : "are"} still loading.`;

export function BoxesPanel({ project, assembly }: { project: Project; assembly: Assembly }) {
  const { components, failure } = useBoxes(assembly.id);
  return (
    <Section title={TITLE} actions={<IconButton icon="close" label={`Close ${TITLE.toLowerCase()}`} onClick={endTask} />}>
      {failure && <ErrorNote>{NOT_REFRESHED} {failure.message}</ErrorNote>}
      {components.length === 0 && !failure && <p className="ui-empty">No component is shown as a box.</p>}
      <BoxedList project={project} assembly={assembly} boxes={components} />
    </Section>
  );
}
