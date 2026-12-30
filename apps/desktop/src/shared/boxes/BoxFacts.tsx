import "./boxes.css";

import type { BoxedComponent, Footprint, Project } from "../contract";
import { sentence } from "../ipc/failure";
import { HeightField } from "./HeightField";
import { madeUpHeight } from "./heights";

interface BoxFactsProps {
  project: Project;
  /** Nothing for a component that is shown with its 3D shape. */
  box: BoxedComponent | undefined;
  footprint: Footprint | undefined;
}

/** Why allsmith has made up the body of a component, and how high it is. */
export function BoxFacts({ project, box, footprint }: BoxFactsProps) {
  if (!box) return null;
  const facts = ["allsmith has made up a simple body for it.", sentence(box.reason), madeUpHeight(box, project.units)];
  return (
    <>
      <p className="bx-remark">{facts.filter(Boolean).join(" ")}</p>
      {footprint && <HeightField key={footprint.id} project={project} footprint={footprint} />}
    </>
  );
}
