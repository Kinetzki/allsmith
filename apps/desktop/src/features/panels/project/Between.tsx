import type { Datum, MeasuredThing, ModelRef } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { useProject, useSession } from "../../../shared/state/session";
import { useReply } from "../../../shared/state/useReply";
import { ErrorNote, type Fact, Facts, Settling } from "../../../shared/ui";
import { formatAngle } from "../../../shared/units/angle";
import { formatLengthWithUnit } from "../../../shared/units/length";

const DATUMS: Record<Datum, string> = { plane: "Plane", axis: "Axis", line: "Line", center: "Center" };

interface BetweenProps {
  /** Where both are. */
  model: ModelRef;
  a: MeasuredThing;
  b: MeasuredThing;
}

/** How two faces or edges lie to each other. After a change, what was measured stays until the new answer is there. */
export function Between({ model, a, b }: BetweenProps) {
  const units = useProject()?.units ?? "millimeters";
  const revision = useSession((state) => state.snapshot?.revision);
  const reply = useReply(JSON.stringify([model, a, b, revision]), () => backend.query.measure(model, a, b));
  if (!reply) return <Settling>Measuring…</Settling>;
  if (!reply.value) return <ErrorNote>{reply.failure?.message}</ErrorNote>;
  const { distance, between, angle } = reply.value;
  const facts: Fact[] = [
    ["Distance", formatLengthWithUnit(distance, units)],
    ...between.map(({ from, to, distance }): Fact => [`${DATUMS[from]} to ${to}`, formatLengthWithUnit(distance, units)]),
  ];
  if (angle !== null) facts.push(["Angle", `${formatAngle(angle)}°`]);
  return <Facts facts={facts} />;
}
