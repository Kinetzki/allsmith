import type { Wire } from "../../../shared/contract";
import { distance2 } from "../../../shared/geometry/vector";
import { Facts } from "../../../shared/ui";
import { formatLengthWithUnit } from "../../../shared/units/length";
import type { OpenPage } from "../model/open";
import { NetOf } from "./NetOf";

export function WireDetails({ open, name, wire }: { open: OpenPage; name: string; wire: Wire }) {
  return (
    <div className="fl-form">
      <NetOf open={open} item={name} />
      <Facts
        facts={[
          ["Length", formatLengthWithUnit(distance2(wire.from, wire.to), open.project.units)],
          ["Page", open.page.name],
        ]}
      />
    </div>
  );
}
