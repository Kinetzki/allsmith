import { toFailure } from "../../../shared/ipc/failure";
import { undo } from "../../../shared/state/session";
import { Button, IconButton } from "../../../shared/ui";
import { tellOverBoard } from "../changes";
import { editor } from "../editor";
import type { OpenBoard } from "../model/open";
import type { Suggested } from "./suggest";

export function SuggestedNote({ open, suggested }: { open: OpenBoard; suggested: Suggested }) {
  const { words, withoutRoom, canUndo } = suggested;
  const takeBack = () => undo().catch((cause: unknown) => tellOverBoard(open.board.id, toFailure(cause)));
  return (
    <section className="bd-options bd-router bd-result" aria-label="Suggested places" title={withoutRoom.join(", ")}>
      <div role="status">
        {words.map((sentence) => (
          <p key={sentence}>{sentence}</p>
        ))}
      </div>
      <IconButton icon="close" label="Close" onClick={() => editor.set({ suggested: undefined })} />
      {canUndo && (
        <div className="bd-choices">
          <Button icon="undo" onClick={() => void takeBack()}>
            Undo
          </Button>
        </div>
      )}
    </section>
  );
}
