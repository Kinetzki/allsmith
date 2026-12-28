import "./boxes.css";

import type { BoxedComponent, Footprint, Project } from "../contract";
import { sentence } from "../ipc/failure";
import { HeightField } from "./HeightField";

interface BoxFactsProps {
  project: Project;
  /** Nothing for a component that is shown with its 3D shape. */
  box: BoxedComponent | undefined;
  footprint: Footprint | undefined;
}

/** Why a box stands in for a component, and how high it is. */
export function BoxFacts({ project, box, footprint }: BoxFactsProps) {
  if (!box) return null;
  return (
    <>
      <p className="bx-remark">A box stands in for it. {sentence(box.reason)}</p>
      {footprint && <HeightField key={footprint.id} project={project} footprint={footprint} />}
    </>
  );
}
