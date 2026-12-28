import { render } from "@testing-library/react";

import { IDS } from "../../src/dev/sample";
import { AssemblyToolbar } from "../../src/features/panels/assembly/AssemblyToolbar";
import { AssemblyTree } from "../../src/features/panels/assembly/AssemblyTree";
import { AssemblyTaskPanel } from "../../src/features/panels/TaskPanel";
import { BoxesLine } from "../../src/shared/boxes/Boxes";
import type { FrameRef, Joint, Project } from "../../src/shared/contract";
import { useSession } from "../../src/shared/state/session";
import { openDocument } from "../../src/shared/state/workspace";
import { openSample, settle } from "./open";

export const { assembly: ASSEMBLY, bracketInstance: BRACKET, pinInstance: PIN } = IDS;

const nowhere = () => undefined;

function Panels() {
  const snapshot = useSession((state) => state.snapshot);
  const [assembly] = snapshot?.project.assemblies ?? [];
  if (!snapshot || !assembly) return null;
  const common = { project: snapshot.project, assembly, state: snapshot.assemblies[assembly.id] };
  return (
    <>
      <AssemblyToolbar {...common} />
      <AssemblyTree {...common} />
      <BoxesLine model={{ type: "assembly", id: assembly.id }} />
      <AssemblyTaskPanel {...common} onShowOnBoard={nowhere} />
    </>
  );
}

export async function open(prepare?: (project: Project) => void) {
  const fake = await openSample(prepare);
  openDocument({ type: "assembly", id: ASSEMBLY });
  render(<Panels />);
  await settle();
  return fake;
}

/** A face or edge as a joint refers to it. */
export const shape = (kind: "face" | "edge", name: string): FrameRef => ({ type: "shape", shape: { kind, name, neighbors: [] } });

export const joint: Joint = {
  id: IDS.joint,
  name: "Hinge",
  parent: { instance: BRACKET, at: { type: "origin" } },
  child: { instance: PIN, at: shape("face", `${IDS.pinBody}/bottom`) },
  flip: true,
  motion: { type: "revolute", angle: 30 },
};
