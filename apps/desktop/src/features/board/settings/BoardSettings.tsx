import type { ReactNode } from "react";

import { useRoutedBoard } from "../../../shared/state/routing";
import { Button, Dialog, LockedWhen, Tabs } from "../../../shared/ui";
import { openSettings, type SettingsTab } from "../editor";
import type { OpenBoard } from "../model/open";
import { EdgeTab } from "./EdgeTab";
import { FiguresTab } from "./FiguresTab";
import { LayersTab } from "./LayersTab";
import { OpeningsTab } from "./OpeningsTab";
import { RulesTab } from "./RulesTab";

/** What holds for the whole board. Every change is sent at once and can be undone like any other. */
export function BoardSettings({ open, tab }: { open: OpenBoard; tab: SettingsTab }) {
  const close = () => openSettings(undefined);
  const isLocked = useRoutedBoard({ type: "board", id: open.board.id }) !== undefined;
  const lockable = (content: ReactNode) => <LockedWhen isLocked={isLocked}>{content}</LockedWhen>;
  return (
    <Dialog
      title={`Setup of ${open.board.name}`}
      onCancel={close}
      width="medium"
      actions={
        <Button variant="primary" data-autofocus onClick={close}>
          Done
        </Button>
      }
    >
      {isLocked && <p role="status">The router is working on this board. Until it is done, nothing here can be changed.</p>}
      <Tabs<SettingsTab>
        className="bd-setup"
        accessibleName="Setup of the board"
        open={tab}
        onOpen={openSettings}
        tabs={[
          { name: "edge", title: "Edge", content: lockable(<EdgeTab {...open} />) },
          { name: "layers", title: "Layers", content: lockable(<LayersTab {...open} />) },
          { name: "rules", title: "Rules", content: lockable(<RulesTab {...open} />) },
          { name: "openings", title: "Openings", content: lockable(<OpeningsTab {...open} />) },
          { name: "figures", title: "Figures", content: <FiguresTab open={open} isShown={tab === "figures"} /> },
        ]}
      />
    </Dialog>
  );
}
