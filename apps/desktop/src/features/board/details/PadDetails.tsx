import { useNets } from "../../../shared/state/useNets";
import { ErrorNote, type Fact, Facts } from "../../../shared/ui";
import { type OpenBoard, requestFor } from "../model/open";
import { NetButton } from "../nets/NetButton";

/** A single pad with its net, which only the app knows. */
export function PadDetails({ open, item, facts }: { open: OpenBoard; item: string; facts: Fact[] }) {
  const reply = useNets(requestFor(open), [item]);
  if (reply?.failure) return <ErrorNote>The net could not be read. {reply.failure.message}</ErrorNote>;
  const net = reply?.value?.[0];
  return (
    <div className="fl-form">
      <Facts facts={[...facts, ["Net", net === undefined ? "" : (net ?? "None")]]} />
      <NetButton net={net} />
    </div>
  );
}
