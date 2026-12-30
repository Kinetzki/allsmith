import { openProblems } from "../../features/panels";
import type { BoardId, CheckedItem } from "../../shared/contract";
import { sentence } from "../../shared/ipc/failure";
import { problemCountsOf } from "../../shared/state/problemCounts";
import { session } from "../../shared/state/session";
import { Button, Dialog } from "../../shared/ui";
import { countsInWords } from "../../shared/units/count";
import { closeQuestion, type Question, type RefusedBoard } from "../shell";

/** So few of each board that the next one is in sight. All can be read in the list of the board. */
const MOST_OF_EACH = 5;

export function BoardProblemsDialog({ question }: { question: Extract<Question, { type: "board_problems" }> }) {
  const { refused, exportAnyway } = question;
  const [first, ...others] = refused;

  const showProblems = () => {
    closeQuestion();
    if (first) openProblems(whereErrorsAre(first.board));
  };
  const goAhead = () => {
    closeQuestion();
    void exportAnyway();
  };

  return (
    <Dialog
      title={first && others.length === 0 ? `${first.name} has ${errorsOf(first)}` : `${refused.length} boards have errors`}
      onCancel={closeQuestion}
      actions={
        <>
          <Button variant="danger" onClick={goAhead}>
            Export anyway
          </Button>
          <Button onClick={closeQuestion}>Cancel</Button>
          <Button variant="primary" data-autofocus onClick={showProblems}>
            Show problems
          </Button>
        </>
      }
    >
      <p>Boards made from these files may not work.</p>
      {refused.map((one) => (
        <Errors key={one.board} of={one} isNamed={others.length > 0} />
      ))}
    </Dialog>
  );
}

const errorsOf = ({ total }: RefusedBoard): string => countsInWords([[total, "error"]]);

function Errors({ of, isNamed }: { of: RefusedBoard; isNamed: boolean }) {
  const shown = isNamed ? of.problems.slice(0, MOST_OF_EACH) : of.problems;
  const more = of.total - shown.length;
  const Title = isNamed ? "h4" : "h3";
  return (
    <>
      {isNamed && (
        <h3>
          {of.name}: {errorsOf(of)}
        </h3>
      )}
      <ul className="ap-errors">
        {shown.map(({ title, text }, index) => (
          <li key={index}>
            <Title>{title}</Title>
            <p>{sentence(text)}</p>
          </li>
        ))}
      </ul>
      {more > 0 && <p>and {more} more</p>}
    </>
  );
}

/** The errors of the circuit count, too. Its list is shown only when the board itself has none. */
function whereErrorsAre(id: BoardId): CheckedItem {
  const circuit = session.get().snapshot?.project.boards.find((board) => board.id === id)?.circuit;
  const isBoardFine = problemCountsOf(id)?.errors === 0;
  return circuit && isBoardFine ? { type: "circuit", id: circuit } : { type: "board", id };
}
