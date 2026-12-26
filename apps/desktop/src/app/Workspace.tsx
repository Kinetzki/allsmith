import type { Snapshot } from "../shared/contract";
import { useActivePane, useDocument } from "../shared/state/workspace";
import { contentsOf } from "./workspaces/contents";
import { Layout } from "./workspaces/Layout";
import { Panes } from "./workspaces/Panes";

/** The open documents, and what belongs to the one that the user works on. */
export function Workspace({ snapshot }: { snapshot: Snapshot }) {
  const document = useDocument();
  const pane = useActivePane();
  const { toolbar, tree, panel } = (document && contentsOf(snapshot, document)) ?? {};
  return (
    <Layout subject={`${pane} ${document?.id}`} {...{ toolbar, tree, panel }}>
      <Panes snapshot={snapshot} />
    </Layout>
  );
}
