import type { Board, Project } from "../../shared/contract";
import { type Details, DetailsPanel } from "../../shared/flat/DetailsPanel";
import { useFocusWhenOpened } from "../../shared/flat/useFocusWhenOpened";
import { useRoutedBoard } from "../../shared/state/routing";
import { ItemDetails } from "./details/ItemDetails";
import { SeveralDetails } from "./details/SeveralDetails";
import { detailsOf } from "./model/details";
import { itemOf } from "./model/items";
import { useOpenBoard } from "./useOpenBoard";

/** What is selected on the board. */
export function BoardPanel({ project, board }: { project: Project; board: Board }) {
  const open = useOpenBoard(project, board);
  const panel = useFocusWhenOpened();
  const isLocked = useRoutedBoard({ type: "board", id: board.id }) !== undefined;
  const describe = (name: string): Details | undefined => {
    const item = itemOf(project, board, name);
    if (!item) return undefined;
    const details = detailsOf(project, board, item);
    return { ...details, form: <ItemDetails open={open} name={name} item={item} facts={details.facts} /> };
  };
  return (
    <div ref={panel}>
      <DetailsPanel
        describe={describe}
        common={(items) => <SeveralDetails key={items.join(" ")} open={open} items={items} />}
        isLocked={isLocked}
      />
    </div>
  );
}
