import type { Board, Project } from "../../shared/contract";
import type { IconName } from "../../shared/icons/paths";
import { useItemSelection } from "../../shared/state/itemSelection";
import { useRoutedBoard } from "../../shared/state/routing";
import { ToolButton, useShortcuts } from "../../shared/ui";
import { ArrangeMenu } from "./arranging/ArrangeMenu";
import { placeFootprint } from "./choosing";
import { type BoardTool, chooseTool, openSettings, SELECT, stepBack, useEditor } from "./editor";
import { GridChoice } from "./GridChoice";
import { IntoAssembly } from "./intoAssembly/IntoAssembly";
import { TopLayer } from "./layers/TopLayer";
import { RESTS, useIsInSpace } from "./look/look";
import { movable } from "./model/handling";
import { areLocked } from "./model/locking";
import { SuggestTool } from "./placement/SuggestButtons";
import { closeRoute, prepareRoute, useRouterStage } from "./router/stage";
import { newAreaTool } from "./tools/area";
import { newDrawingTool } from "./tools/draw";
import { NO_TEXT } from "./tools/text";
import { newTrack } from "./tools/track";
import { newVia } from "./tools/via";
import { useBoardTool } from "./useBoardTool";
import { useOpenBoard } from "./useOpenBoard";

interface ToolEntry {
  icon: IconName;
  label: string;
  /** KiCad's, because many users know them. */
  key?: string;
  type: BoardTool["type"];
  choose(): void;
}

/** A tool that is chosen again starts anew. */
const TOOLS: ToolEntry[] = [
  { icon: "track", label: "Track", key: "x", type: "track", choose: () => chooseTool({ type: "track", doing: newTrack() }) },
  { icon: "via", label: "Via", key: "v", type: "via", choose: () => chooseTool({ type: "via", doing: newVia() }) },
  { icon: "area", label: "Copper area", key: "z", type: "area", choose: () => chooseTool({ type: "area", doing: newAreaTool() }) },
  { icon: "footprint", label: "Footprint", key: "a", type: "footprint", choose: placeFootprint },
  { icon: "text", label: "Text", key: "t", type: "text", choose: () => chooseTool({ type: "text", doing: { ...NO_TEXT } }) },
  { icon: "sketch", label: "Draw", type: "draw", choose: () => chooseTool({ type: "draw", doing: newDrawingTool() }) },
  {
    icon: "measure",
    label: "Measure",
    key: "ctrl+shift+m",
    type: "measure",
    choose: () => chooseTool({ type: "measure", doing: {} }),
  },
];

/** What is done at once with whatever is selected or follows the pointer, by the key of the open tool. */
const ACTIONS: { icon: IconName; label: string; shortcut: string; key: string }[] = [
  { icon: "move", label: "Move", shortcut: "M", key: "m" },
  { icon: "turn", label: "Turn", shortcut: "R", key: "r" },
  { icon: "flip", label: "Flip", shortcut: "F", key: "f" },
  { icon: "lock", label: "Lock", shortcut: "L", key: "l" },
  { icon: "delete", label: "Delete", shortcut: "Del", key: "Delete" },
];

const UNLOCK = { icon: "unlock", label: "Unlock" } as const;

/** What can be done on a board, and all of it by key as well. */
export function BoardToolbar({ project, board }: { project: Project; board: Board }) {
  const open = useOpenBoard(project, board);
  const active = useEditor((state) => state.tool);
  const { keys } = useBoardTool(open);
  const selected = useItemSelection((state) => state.selected);
  const isLocked = areLocked(board, movable(project, board, selected)) ?? false;
  const isRouted = useRoutedBoard({ type: "board", id: board.id }) !== undefined;
  const stage = useRouterStage(board.id);
  const isInSpace = useIsInSpace(board.id);
  const rest = isInSpace && { disabled: true, title: RESTS };

  useShortcuts({
    // What a key means to the open tool comes first, such as another layer for a track that is being drawn.
    ...Object.fromEntries(
      TOOLS.flatMap(({ key, choose }) => (key ? [[key, () => (isRouted || isInSpace || keys?.[key] ? false : choose())]] : [])),
    ),
    // A tool puts away first what it has in hand.
    Escape: () => (keys?.Escape ? false : stepBack()),
  });

  return (
    <div className="ui-toolbar bd-toolbar" role="toolbar" aria-label="Board">
      <ToolButton
        icon="select"
        label="Select"
        shortcut="Esc"
        active={active.type === "select"}
        onClick={() => chooseTool(SELECT)}
      />
      {TOOLS.map(({ icon, label, key, type, choose }) => (
        <ToolButton
          key={type}
          icon={icon}
          label={label}
          shortcut={key?.replace(/\b\w/g, (letter) => letter.toUpperCase())}
          active={active.type === type}
          disabled={isRouted}
          {...rest}
          onClick={choose}
        />
      ))}
      <span className="ui-toolbar-divider" />
      {ACTIONS.map(({ key, ...button }) => (
        <ToolButton
          key={key}
          {...button}
          {...(key === "l" && isLocked && UNLOCK)}
          disabled={!keys?.[key]}
          {...rest}
          onClick={() => void keys?.[key]?.(undefined)}
        />
      ))}
      <span className="ui-toolbar-divider" />
      <ArrangeMenu open={open} rest={rest} />
      <SuggestTool open={open} />
      <ToolButton
        icon="route"
        label="Route…"
        active={stage === "preparing" || stage === "working"}
        disabled={isRouted}
        {...rest}
        onClick={stage === "preparing" ? closeRoute : prepareRoute}
      />
      <span className="ui-toolbar-divider" />
      <TopLayer open={open} rest={rest} />
      <GridChoice open={open} rest={rest} />
      <span className="ui-toolbar-divider" />
      <ToolButton icon="settings" label="Board setup" onClick={() => openSettings("edge")} />
      <IntoAssembly key={board.id} project={project} board={board} />
    </div>
  );
}
