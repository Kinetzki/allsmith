import { useMemo } from "react";

import type { Board, Project } from "../../shared/contract";
import { ComponentList } from "../../shared/flat/ComponentList";
import { useItemSelection } from "../../shared/state/itemSelection";
import { useRoutedBoard } from "../../shared/state/routing";
import { LayerList } from "./layers/LayerList";
import { useIsInSpace } from "./look/look";
import { listedComponents, showComponent } from "./model/components";
import { SuggestForAll } from "./placement/SuggestButtons";
import { takeUp } from "./subjects";
import { useOpenBoard } from "./useOpenBoard";

/** What a board consists of: its layers, which only its flat picture can show and hide, and what belongs on it. */
export function BoardTree({ project, board }: { project: Project; board: Board }) {
  const open = useOpenBoard(project, board);
  const components = useMemo(() => listedComponents(project, board), [project, board]);
  const selected = useItemSelection((state) => state.selected);
  const isLocked = useRoutedBoard({ type: "board", id: board.id }) !== undefined;
  const isInSpace = useIsInSpace(board.id);
  return (
    <>
      {!isInSpace && <LayerList project={project} board={board} />}
      <ComponentList
        components={components}
        isLocked={isLocked}
        isSelected={(name) => selected.includes(name)}
        placeAll={<SuggestForAll open={open} />}
        onChoose={(name) => showComponent(project, board, name)}
        onPlace={(name) => takeUp(open, name)}
      />
    </>
  );
}
