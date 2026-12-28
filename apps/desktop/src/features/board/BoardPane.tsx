import { type ReactNode, useEffect } from "react";

import type { Board, Project } from "../../shared/contract";
import { useIsActivePane } from "../../shared/state/pane";
import { useShortcuts } from "../../shared/ui";
import { resetEditor, useEditor } from "./editor";
import { FlatBoard } from "./FlatBoard";
import { BoardInSpace, type OverSpace } from "./look/BoardInSpace";
import { useBoardLook } from "./look/look";
import { LookSwitch } from "./look/LookSwitch";
import { BoardSettings } from "./settings/BoardSettings";
import { useOpenBoard } from "./useOpenBoard";

interface BoardPaneProps {
  project: Project;
  board: Board;
  /** The board in 3D, with this over it. */
  inSpace(over: OverSpace): ReactNode;
}

/** A board, flat or in 3D. */
export function BoardPane({ project, board, inSpace }: BoardPaneProps) {
  const isActive = useIsActivePane();
  const open = useOpenBoard(project, board);
  const settings = useEditor((state) => state.settings);
  const { look, place, turnTo } = useBoardLook(board.id);
  const controls = <LookSwitch look={look} onChange={turnTo} />;

  // KiCad opens its 3D viewer with this key. Held down, it switches only once.
  useShortcuts({ "alt+3": ({ repeat }) => isActive && (repeat || turnTo(look === "2d" ? "3d" : "2d")) });
  useEffect(() => (isActive ? resetEditor : undefined), [board.id, isActive]);

  return (
    <>
      <div className="bd-pane" ref={place}>
        {look === "3d" ? (
          <BoardInSpace open={open} controls={controls} inSpace={inSpace} />
        ) : (
          <FlatBoard open={open} controls={controls} />
        )}
      </div>
      {settings && <BoardSettings open={open} tab={settings} />}
    </>
  );
}
