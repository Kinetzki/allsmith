import { type KeyboardEvent, type ReactNode, useId, useMemo, useRef, useState } from "react";

import type { CheckedItem } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";
import type { IconName } from "../../../shared/icons/paths";
import { sentence } from "../../../shared/ipc/failure";
import { useProblems } from "../../../shared/state/useProblems";
import { Button, ErrorNote, Section, Settling } from "../../../shared/ui";
import { type ProblemGuide, ProblemRow } from "./ProblemRow";
import { leaveRow } from "./rows";
import { type BrokenRule, type ListedProblem, sortProblems } from "./sorting";
import { useKeptFocus } from "./useKeptFocus";

/** So many are shown of each rule at first, and ten times as many whenever the user wants more. */
const FIRST = 50;

interface ProblemListProps extends ProblemGuide {
  item: CheckedItem;
  isShown: boolean;
}

/** What is wrong with a circuit or board, the worst first, what the user decided to live with, and what nobody checked. */
export function ProblemList({ item, isShown, ...guide }: ProblemListProps) {
  const { found, wasChecked, failure } = useProblems(item, isShown);
  const { errors, warnings, accepted } = useMemo(() => sortProblems(found?.problems ?? []), [found]);
  const unchecked = found?.not_judged ?? [];
  const list = useRef<HTMLDivElement>(null);
  const keptFocus = useKeptFocus(list);

  const show = (icon: IconName, rules: BrokenRule[]) =>
    rules.map((broken) => (
      <Rule key={broken.rule} icon={icon} broken={broken}>
        {(listed) => <ProblemRow key={listed.key} item={item} listed={listed} {...guide} />}
      </Rule>
    ));

  const goThroughRows = (event: KeyboardEvent<HTMLElement>) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step && leaveRow(event.currentTarget, event.target as Element, step)) event.preventDefault();
  };

  return (
    <div className="pn-problems" ref={list} tabIndex={-1} onKeyDown={goThroughRows} {...keptFocus}>
      {failure && <ErrorNote>The list could not be refreshed. {failure.message}</ErrorNote>}
      {wasChecked && errors.length + warnings.length === 0 && (
        <p className="ui-empty">Nothing needs your attention here.</p>
      )}
      {errors.length > 0 && <Section title={`Errors (${amountOf(errors)})`}>{show("error", errors)}</Section>}
      {warnings.length > 0 && <Section title={`Warnings (${amountOf(warnings)})`}>{show("warning", warnings)}</Section>}
      <Fold name="Accepted" amount={amountOf(accepted)}>
        {show("check", accepted)}
      </Fold>
      <Fold name="Not checked" amount={unchecked.length}>
        <ul className="pn-unchecked">
          {unchecked.map((what) => (
            <li key={what}>{sentence(what)}</li>
          ))}
        </ul>
      </Fold>
      {found && !found.is_settled && <Settling />}
    </div>
  );
}

const amountOf = (rules: BrokenRule[]) => rules.reduce((amount, { problems }) => amount + problems.length, 0);

interface FoldProps {
  name: string;
  amount: number;
  children: ReactNode;
}

/** What need not be in sight all the time. It is closed at first, and not there at all while it is empty. */
function Fold({ name, amount, children }: FoldProps) {
  const [isOpen, setOpen] = useState(false);
  if (amount === 0) return null;
  return (
    <section className="ui-section" aria-label={name}>
      <h2>
        <button type="button" className="pn-fold" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>
          <Icon name={isOpen ? "chevron_down" : "chevron_right"} />
          {name} ({amount})
        </button>
      </h2>
      {isOpen && children}
    </section>
  );
}

interface RuleProps {
  icon: IconName;
  broken: BrokenRule;
  children(listed: ListedProblem): ReactNode;
}

/** Everything that breaks one rule. */
function Rule({ icon, broken: { title, problems }, children }: RuleProps) {
  const id = useId();
  const [most, setMost] = useState(FIRST);
  const shown = problems.slice(0, most);
  return (
    <div className="pn-rule" role="group" aria-labelledby={id}>
      <h3 id={id} className={`pn-${icon}`}>
        <Icon name={icon} size={14} />
        <span>{title}</span> <span className="pn-rule-amount">{problems.length}</span>
      </h3>
      <ul>{shown.map(children)}</ul>
      {shown.length < problems.length && (
        // A new button each time, so that the focus goes on with the first of the new rows.
        <Button key={most} variant="quiet" onClick={() => setMost(most * 10)}>
          Show more
        </Button>
      )}
    </div>
  );
}
