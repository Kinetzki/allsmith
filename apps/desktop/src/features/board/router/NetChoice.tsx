import { LONGEST_NAME } from "../../../shared/model/limits";
import { IconButton, TextProperty } from "../../../shared/ui";
import type { ChosenNets } from "./useChosenNets";

/** The nets to route: those of what is selected on the board, and whatever is typed. */
export function NetChoice({ nets, others, add, remove }: ChosenNets) {
  return (
    <>
      {nets.length > 0 ? (
        <ul className="bd-nets" aria-label="Nets to route">
          {nets.map((net) => (
            <li key={net}>
              {net}
              <IconButton icon="close" label={`Leave ${net} out`} onClick={() => remove(net)} />
            </li>
          ))}
        </ul>
      ) : (
        <p>Select parts, pads or tracks on the board, or type a name.</p>
      )}
      <TextProperty label="Add a net" value="" suggestions={others} maxLength={LONGEST_NAME} send={add} />
    </>
  );
}
