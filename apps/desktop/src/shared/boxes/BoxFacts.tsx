import "./boxes.css";

import { Fragment } from "react";

import type { BoxedComponent, Footprint, Project } from "../contract";
import { fieldReason, sentence } from "../ipc/failure";
import { reachOf } from "../model/usage";
import { ChooseShape } from "../shapes/ChooseShape";
import { HeightField } from "./HeightField";
import { keepLostRefusal, madeUpHeight } from "./heights";

interface BoxFactsProps {
  project: Project;
  /** Nothing for a component that is shown with its 3D shape. */
  box: BoxedComponent | undefined;
  footprint: Footprint | undefined;
}

/** Why allsmith has made up the body of a component, how high it is, and a way to its real shape. */
export function BoxFacts({ project, box, footprint }: BoxFactsProps) {
  if (!box) return null;
  const facts = ["allsmith has made up a simple body for it.", sentence(box.reason), madeUpHeight(box, project.units)];
  return (
    <>
      <p className="bx-remark">{facts.filter(Boolean).join(" ")}</p>
      {footprint && (
        <Fragment key={footprint.id}>
          <HeightField project={project} footprint={footprint} />
          {!box.is_loading && (
            <ChooseShape
              footprint={footprint}
              hint={reachOf(project, footprint)}
              onLost={(failure) => keepLostRefusal(`${footprint.name} has no new 3D shape. ${fieldReason(failure)}`)}
            />
          )}
        </Fragment>
      )}
    </>
  );
}
