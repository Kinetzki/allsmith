import type { Measured } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";

type Judgement = "passed" | "failed" | "undecided";

const LOOKS = {
  passed: { icon: "check", word: "Passed" },
  failed: { icon: "error", word: "Failed" },
  undecided: { icon: "warning", word: "Not decided" },
} as const;

/** Nothing without limits. After a stop, nobody can tell whether the other runs would have passed (A378). */
export function judgementOn({ passed, at_least, at_most }: Measured): Judgement | undefined {
  if (passed !== undefined) return passed ? "passed" : "failed";
  return at_least == null && at_most == null ? undefined : "undecided";
}

export const Judged = ({ as, children = LOOKS[as].word }: { as: Judgement; children?: string }) => (
  <span className={`sm-${as}`}>
    <Icon name={LOOKS[as].icon} size={14} />
    {children}
  </span>
);

/** What becomes of all of them together. */
export function Verdict({ measurements }: { measurements: Measured[] }) {
  const all = measurements.flatMap((measured) => judgementOn(measured) ?? []);
  if (all.length === 0) return null;
  const failed = all.filter((one) => one === "failed").length;
  if (failed > 0) return <Judged as="failed">{`${failed} of ${all.length} failed`}</Judged>;
  return all.includes("undecided") ? <Judged as="undecided" /> : <Judged as="passed">All passed</Judged>;
}
