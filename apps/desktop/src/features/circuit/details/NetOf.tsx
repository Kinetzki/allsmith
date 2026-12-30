import { useNets } from "../../../shared/state/useNets";
import { ErrorNote, Facts } from "../../../shared/ui";
import { type OpenPage, requestFor } from "../model/open";
import { NetButtons } from "./NetButtons";

/** The net that a wire or pin belongs to, also when it got its name elsewhere. */
export function NetOf({ open, item }: { open: OpenPage; item: string }) {
  const reply = useNets(requestFor(open), [item]);
  if (reply?.failure) return <ErrorNote>The net could not be read. {reply.failure.message}</ErrorNote>;
  const net = reply?.value?.[0];
  return (
    <>
      <Facts facts={[["Net", net === undefined ? "" : (net ?? "None")]]} />
      {net && <NetButtons open={open} net={net} />}
    </>
  );
}
