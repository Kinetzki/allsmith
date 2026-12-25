import type { ReactNode } from "react";

import { PartChoice } from "../../shared/flat/PartChoice";
import type { Popup } from "../../shared/flat/PlacedPopup";
import { TypingForm } from "../../shared/flat/TypingForm";
import { MenuList } from "../../shared/ui";
import { AreaOptions } from "./AreaOptions";
import { chooseFootprint } from "./choosing";
import { DrawOptions } from "./DrawOptions";
import { type BoardTool, editor } from "./editor";
import { trackerOf } from "./laying";
import { plainName } from "./layers/names";
import { copperOf } from "./layers/stack";
import type { OpenBoard } from "./model/open";
import { TrackOptions } from "./TrackOptions";

/** What the open tool has to be told. It stays in sight as long as the tool is open. */
export function optionsOf(tool: BoardTool, open: OpenBoard, onEscape: () => void): ReactNode {
  switch (tool.type) {
    case "track":
      return <TrackOptions open={open} doing={tool.doing} />;
    case "area":
      return <AreaOptions open={open} doing={tool.doing} />;
    case "footprint":
      return <PartChoice name={tool.doing.chosen?.name} onChoose={() => void chooseFootprint()} />;
    case "text":
      return (
        <TypingForm
          label="Text"
          hint="Shift+Enter begins a new line."
          state={tool.doing}
          onType={(typed) => editor.set({ tool: { type: "text", doing: { ...tool.doing, typed } } })}
          onEscape={onEscape}
          hasLines
        />
      );
    case "draw":
      return <DrawOptions open={open} doing={tool.doing} />;
    default:
      return undefined;
  }
}

/** On which layer a track goes on, when there are several to choose from. */
export function popupOf(tool: BoardTool, open: OpenBoard): Popup | undefined {
  if (tool.type !== "track" || !tool.doing.leaving) return undefined;
  const { doing } = tool;
  const { leaving: pointer, layer: from } = doing;
  if (!pointer) return undefined;
  const { changeLayer } = trackerOf(doing).actionsOn(open);
  const others = copperOf(open.board).filter((layer) => layer !== from);
  return {
    at: pointer.at,
    content: (
      <MenuList
        accessibleName="Go on on"
        entries={others.map((layer) => ({
          type: "item",
          label: plainName(layer),
          run: () => void changeLayer(pointer, layer),
        }))}
        onClose={() => editor.set({ tool: { type: "track", doing: { ...doing, leaving: undefined } } })}
      />
    ),
  };
}
