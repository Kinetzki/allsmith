import type { Assembly, Project, Weight } from "../../../shared/contract";
import { endTask } from "../../../shared/state/workspace";
import { ErrorNote, Facts, IconButton, Section, Settling } from "../../../shared/ui";
import { countsInWords, namesInWords } from "../../../shared/units/count";
import { MaterialField } from "../project/Look";
import { useWeight, weightFacts } from "../project/weight";

/** What an assembly weighs, and what is not counted. */
export function WeightPanel({ project, assembly }: { project: Project; assembly: Assembly }) {
  const reply = useWeight({ type: "assembly", id: assembly.id });
  return (
    <Section title="Weight" actions={<IconButton icon="close" label="Close weight" onClick={endTask} />}>
      {!reply && <Settling>Adding up…</Settling>}
      {reply?.failure && <ErrorNote>{reply.failure.message}</ErrorNote>}
      {reply?.value && <Counted project={project} weight={reply.value} />}
    </Section>
  );
}

function Counted({ project, weight }: { project: Project; weight: Weight }) {
  const facts = weightFacts(weight, project.units);
  const without = project.parts.filter(({ id }) => weight.without_material.includes(id));
  const boards = project.boards.filter(({ id }) => weight.boards.includes(id)).map(({ name }) => name);
  return (
    <>
      {facts.length > 0 ? (
        <>
          <Facts facts={facts} />
          <p className="ui-empty">This is the weight of solid parts. A 3D print with a filling is lighter.</p>
        </>
      ) : (
        <p className="ui-empty">Nothing in this assembly has a weight yet.</p>
      )}
      {without.length > 0 && (
        <section aria-label="Without a material">
          <p className="ui-empty">
            {countsInWords([[without.length, "part"]])} without a material {without.length === 1 ? "is" : "are"} not
            counted. Set what {without.length === 1 ? "it is" : "they are"} made of here:
          </p>
          <div className="pn-form">
            {without.map((part) => (
              <MaterialField key={part.id} label={part.name} part={part} />
            ))}
          </div>
        </section>
      )}
      {boards.length > 0 && (
        <p className="ui-empty">Boards and what is on them are not counted: {namesInWords(boards, 6)}.</p>
      )}
    </>
  );
}
