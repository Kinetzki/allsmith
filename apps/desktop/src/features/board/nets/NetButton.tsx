import type { NetName } from "../../../shared/contract";
import { CounterpartButton } from "../../../shared/flat/Counterpart";
import { Button } from "../../../shared/ui";
import { showNet } from "./show";

/** Leads from something to all that it is connected with, here and in the circuit. Nothing for what has no net. */
export function NetButton({ net }: { net: NetName | null | undefined }) {
  if (!net) return null;
  return (
    <>
      <Button icon="visible" title="Dims everything else until you press Esc (N)" onClick={() => showNet(net)}>
        Show the whole net
      </Button>
      <CounterpartButton sought={{ net }} />
    </>
  );
}
