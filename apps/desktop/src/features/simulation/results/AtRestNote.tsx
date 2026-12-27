import type { AtRest } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";

const WORDS: Record<Exclude<AtRest, "both_ways">, string> = {
  switched_on_instead:
    "The simulator alone found another state at rest. What counts here is the state after switching the circuit on.",
  only_switched_on:
    "The simulator alone found no state at rest. What counts here is the state after switching the circuit on.",
  unconfirmed:
    "The simulator alone found this state at rest. Switching the circuit on did not confirm it, so the real circuit " +
    "may come to rest in another state.",
};

/** How far the state at rest can be relied on (A353). Nothing when both ways lead to it. */
export function AtRestNote({ found }: { found: AtRest | undefined }) {
  if (!found || found === "both_ways") return null;
  return (
    <p className="sm-note">
      {found === "unconfirmed" && <Icon name="warning" size={14} />}
      <span>{WORDS[found]}</span>
    </p>
  );
}
