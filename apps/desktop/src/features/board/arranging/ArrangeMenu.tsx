import type { AlignTo, BoardTool as Wish } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";
import { useItemSelection } from "../../../shared/state/itemSelection";
import { useRoutedBoard } from "../../../shared/state/routing";
import { Menu, type MenuEntry } from "../../../shared/ui";
import { openArranging } from "../editor";
import type { OpenBoard } from "../model/open";
import type { Rest } from "../ToolbarSelect";
import { workFromMenu } from "../work/work";
import { chosenFootprints } from "./chosen";

const LINES: [to: AlignTo, label: string][] = [
  ["left", "Align left edges"],
  ["right", "Align right edges"],
  ["top", "Align top edges"],
  ["bottom", "Align bottom edges"],
  ["column", "Align middles above each other"],
  ["row", "Align middles side by side"],
];

/** Sets the selected components in lines, grids and circles. */
export function ArrangeMenu({ open, rest }: { open: OpenBoard; rest: Rest }) {
  const components = chosenFootprints(open, useItemSelection((state) => state.selected));
  const isRouted = useRoutedBoard({ type: "board", id: open.board.id }) !== undefined;
  const entry = (needed: number, label: string, run: () => void): MenuEntry => ({
    type: "item",
    label,
    run,
    lack: components.length < needed ? `needs ${needed} components` : undefined,
  });
  const atOnce = (needed: number, label: string, wish: Wish) => entry(needed, label, () => workFromMenu(open, wish));
  return (
    <Menu
      look="ui-tool-button"
      label={
        <>
          <Icon name="align" size={18} />
          <span>Arrange</span>
        </>
      }
      accessibleName="Arrange"
      title="Set the selected components in a line, a grid or a circle"
      disabled={isRouted}
      {...rest}
      entries={[
        ...LINES.map(([to, label]) => atOnce(2, label, { type: "align", components, to })),
        { type: "separator" },
        atOnce(3, "Spread evenly across", { type: "spread", components, along: "x", gap: null }),
        atOnce(3, "Spread evenly down", { type: "spread", components, along: "y", gap: null }),
        entry(2, "Spread with a gap…", () => openArranging("gap")),
        { type: "separator" },
        entry(2, "Set in a grid…", () => openArranging("grid")),
        entry(2, "Set on a circle…", () => openArranging("circle")),
      ]}
    />
  );
}
