import { useMemo } from "react";

import type { Board, Project } from "../../shared/contract";
import { type Details, DetailsPanel } from "../../shared/flat/DetailsPanel";
import { useFocusWhenOpened } from "../../shared/flat/useFocusWhenOpened";
import { useRoutedBoard } from "../../shared/state/routing";
import { ItemDetails } from "./details/ItemDetails";
import { SeveralDetails } from "./details/SeveralDetails";
import { LayerList } from "./layers/LayerList";
import { listedComponents, showComponent } from "./model/components";
import { detailsOf } from "./model/details";
import { itemOf } from "./model/items";
import { SuggestForAll } from "./placement/SuggestButtons";
import { takeUp } from "./subjects";
import { useOpenBoard } from "./useOpenBoard";

/** The layers, and below them what is selected, or all components on the board. */
export function BoardPanel({ project, board }: { project: Project; board: Board }) {
  const open = useOpenBoard(project, board);
  const components = useMemo(() => listedComponents(project, board), [project, board]);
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
      <LayerList project={project} board={board} />
      <DetailsPanel
        describe={describe}
        common={(items) => <SeveralDetails key={items.join(" ")} open={open} items={items} />}
        components={components}
        isLocked={isLocked}
        placeAll={<SuggestForAll open={open} />}
        onChoose={(name) => showComponent(project, board, name)}
        onPlace={(name) => takeUp(open, name)}
      />
    </div>
  );
}
