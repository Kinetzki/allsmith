import type { Forbidden } from "../../../shared/contract";
import { CheckProperty, type Send } from "../../../shared/ui";

const FORBIDDEN: [name: keyof Forbidden, label: string][] = [
  ["tracks", "Tracks"],
  ["vias", "Vias"],
  ["pads", "Pads"],
  ["areas", "Copper areas"],
  ["components", "Components"],
];

export function KeepoutFields({ forbids, send }: { forbids: Forbidden; send: Send<Forbidden> }) {
  return (
    <>
      <h4>Keeps out</h4>
      <div>
        {FORBIDDEN.map(([name, label]) => (
          <CheckProperty
            key={name}
            label={label}
            value={forbids[name]}
            send={(isKeptOut) => send({ ...forbids, [name]: isKeptOut })}
          />
        ))}
      </div>
    </>
  );
}
