import { CounterpartButton } from "../../../shared/flat/Counterpart";
import type { OpenPage } from "../model/open";
import { RenameNet } from "./RenameNet";

/** What there is to do with a whole net, from anything that belongs to it. */
export const NetButtons = ({ open, net }: { open: OpenPage; net: string }) => (
  <div className="ui-chooser ci-net-buttons">
    <RenameNet open={open} net={net} />
    <CounterpartButton sought={{ net }} />
  </div>
);
