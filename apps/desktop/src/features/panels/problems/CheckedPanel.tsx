import "./problems.css";

import type { ReactNode } from "react";

import type { CheckedItem } from "../../../shared/contract";
import { useProblemCounts } from "../../../shared/state/problemCounts";
import { Tabs } from "../../../shared/ui";
import { Amount, amountsInWords } from "./Amount";
import { openTab, useOpenTab } from "./openTab";
import { ProblemList } from "./ProblemList";
import type { ProblemGuide } from "./ProblemRow";

interface CheckedPanelProps extends ProblemGuide {
  item: CheckedItem;
  /** What else there is to say about the circuit or board. */
  children: ReactNode;
}

/** The details of a circuit or board, and its problems in a tab of their own. */
export function CheckedPanel({ item, children, ...guide }: CheckedPanelProps) {
  const open = useOpenTab();
  const counts = useProblemCounts(item.id);
  return (
    <Tabs
      className="pn-checked"
      accessibleName="Details and problems"
      open={open}
      onOpen={openTab}
      tabs={[
        { name: "details", title: "Details", content: children },
        {
          name: "problems",
          title: (
            <>
              Problems
              {counts && counts.errors > 0 && <Amount severity="error" amount={counts.errors} />}
              {counts && counts.warnings > 0 && <Amount severity="warning" amount={counts.warnings} />}
            </>
          ),
          label: counts && `Problems: ${amountsInWords(counts)}`,
          content: <ProblemList item={item} isShown={open === "problems"} {...guide} />,
        },
      ]}
    />
  );
}
