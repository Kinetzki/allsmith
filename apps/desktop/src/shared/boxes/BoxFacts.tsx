import "./boxes.css";

import { Fragment } from "react";

import type { BoxedComponent, Footprint, Project } from "../contract";
import { type Failure, fieldReason, sentence } from "../ipc/failure";
import { reachOf } from "../model/usage";
import { ChooseShape } from "../shapes/ChooseShape";
import { ShapeList } from "../shapes/ShapeList";
import { HeightField } from "./HeightField";
import { keepLostRefusal, madeUpHeight } from "./heights";

interface BoxFactsProps {
  project: Project;
  /** Nothing for a component that is shown with a 3D shape of its own. */
  box: BoxedComponent | undefined;
  footprint: Footprint | undefined;
}

/**
 * What a component looks like in 3D: why allsmith has made up its body and how high that is, and its real shape, which
 * can be corrected here because its place is seen here.
 */
export function BoxFacts({ project, box, footprint }: BoxFactsProps) {
  const facts = box && [
    !box.is_similar && "allsmith has made up a simple body for it.",
    sentence(box.reason),
    madeUpHeight(box, project.units),
  ];
  return (
    <>
      {facts && <p className="bx-remark">{facts.filter(Boolean).join(" ")}</p>}
      {footprint && (
        <Fragment key={footprint.id}>
          {box && <HeightField project={project} footprint={footprint} />}
          <RealShape project={project} box={box} footprint={footprint} />
        </Fragment>
      )}
    </>
  );
}

function RealShape({ project, box, footprint }: BoxFactsProps & { footprint: Footprint }) {
  const { name, models } = footprint;
  // One that KiCad should have and has not is of no use here, but one from a file can be taken away again.
  const isListed = !box || box.is_loading || box.is_similar || models.some(({ origin }) => origin?.type === "file");
  const hasList = isListed && models.length > 0;
  if (!box && !hasList) return null;
  const keep = (failure: Failure) =>
    keepLostRefusal(`The 3D shapes of ${name} stay as they were. ${fieldReason(failure)}`);
  const reach = reachOf(project, footprint);
  return (
    <ChooseShape
      footprint={footprint}
      units={project.units}
      hint={hasList ? `Adds another 3D shape. ${reach}` : reach}
      onLost={keep}
    >
      {hasList && <ShapeList footprint={footprint} units={project.units} onLost={keep} />}
    </ChooseShape>
  );
}
