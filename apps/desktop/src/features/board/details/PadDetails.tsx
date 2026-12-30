import type { Pad } from "../../../shared/contract";
import { useNets } from "../../../shared/state/useNets";
import { ErrorNote, type Fact, Facts } from "../../../shared/ui";
import { PadButtons } from "../copper/CopperButtons";
import { type OpenBoard, requestFor } from "../model/open";

interface PadDetailsProps {
  open: OpenBoard;
  /** As the picture calls it. */
  item: string;
  pad: Pad;
  facts: Fact[];
}

/** A single pad with its net, which only the app knows. */
export function PadDetails({ open, item, pad, facts }: PadDetailsProps) {
  const reply = useNets(requestFor(open), [item]);
  if (reply?.failure) return <ErrorNote>The net could not be read. {reply.failure.message}</ErrorNote>;
  const net = reply?.value?.[0];
  return (
    <div className="fl-form">
      <Facts facts={[...facts, ["Net", net === undefined ? "" : (net ?? "None")]]} />
      <PadButtons open={open} pad={pad} net={net} />
    </div>
  );
}
