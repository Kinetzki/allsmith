import { useItemSelection } from "../../../shared/state/itemSelection";
import { useRoutedBoard } from "../../../shared/state/routing";
import { Button, ToolButton } from "../../../shared/ui";
import { useEditor } from "../editor";
import { RESTS, useIsInSpace } from "../look/look";
import type { OpenBoard } from "../model/open";
import { suggestPlaces } from "./suggest";
import { forUnplaced, type Wish, wishFor } from "./wish";

/** For what is selected, or for all components without a place. */
export function SuggestTool({ open }: { open: OpenBoard }) {
  const selected = useItemSelection((state) => state.selected);
  const wish = wishFor(open, selected);
  const label = wish.components ? `Suggest places (${wish.amount})` : "Suggest places";
  return <ToolButton icon="arrange" {...useOffer(open, wish, label)} />;
}

/** Beside the list of the components without a place, for all of them. */
export function SuggestForAll({ open }: { open: OpenBoard }) {
  const { label, ...rest } = useOffer(open, forUnplaced(open), "Suggest places");
  return <Button {...rest}>{label}</Button>;
}

function useOffer(open: OpenBoard, wish: Wish, label: string) {
  const isPlacing = useEditor((state) => state.isPlacing);
  const isRouted = useRoutedBoard({ type: "board", id: open.board.id }) !== undefined;
  const isInSpace = useIsInSpace(open.board.id);
  const title = isInSpace ? RESTS : wish.title;
  return {
    label: isPlacing ? "Placing…" : label,
    title: isPlacing ? "Looking for the best places. This takes 10 seconds at most." : title,
    "aria-busy": isPlacing,
    disabled: isPlacing || isRouted || isInSpace || wish.amount === 0,
    onClick: () => void suggestPlaces(open, wish),
  };
}
