import type { BoardWork, Remark } from "../../../shared/contract";
import { useFirstOnes } from "../../../shared/flat/useFirstOnes";
import { sentence } from "../../../shared/ipc/failure";
import { IconButton } from "../../../shared/ui";
import { countsInWords } from "../../../shared/units/count";
import { editor } from "../editor";
import { showAmong } from "../model/components";
import type { OpenBoard } from "../model/open";

const LISTS = [
  ["left_out", "Left out"],
  ["to_check", "Check these"],
  ["not_judged", "Not checked"],
] as const;

/** What the last tool did, until the user closes it. */
export function WorkNote({ open, work }: { open: OpenBoard; work: BoardWork }) {
  return (
    <section className="bd-options bd-router bd-result" aria-label="What was done">
      <div role="status">
        {doneInWords(work).map((words) => (
          <p key={words}>{words}</p>
        ))}
      </div>
      <IconButton icon="close" label="Close" onClick={() => editor.set({ work: undefined })} />
      {LISTS.map(([list, title]) => (
        <Remarks key={list} open={open} title={title} remarks={work[list]} />
      ))}
    </section>
  );
}

/** Only what was done to copper is summed up by the app. */
function doneInWords({ done, summary, left_out }: BoardWork): string[] {
  if (summary.length > 0) return summary.map(sentence);
  if (done.length > 0) return [`${countsInWords([[done.length, "component"]])} moved.`];
  return [left_out.length > 0 ? "Nothing was moved." : "Nothing to do, they stand like that already."];
}

/** Those that are about something on the board lead to it. */
function Remarks({ open, title, remarks }: { open: OpenBoard; title: string; remarks: Remark[] }) {
  const { shown, rest } = useFirstOnes(remarks, "entries");
  if (remarks.length === 0) return null;
  return (
    <div className="bd-remarks" role="group" aria-label={title}>
      <h3>{title}</h3>
      <ul>
        {shown.map(({ items, what, reason }) => {
          const words = sentence(`${what} ${reason}`);
          return (
            <li key={[words, ...items].join(" ")}>
              {items.length > 0 ? (
                <button type="button" onClick={() => showAmong(open, items)}>
                  {words}
                </button>
              ) : (
                <p>{words}</p>
              )}
            </li>
          );
        })}
      </ul>
      {rest}
    </div>
  );
}
