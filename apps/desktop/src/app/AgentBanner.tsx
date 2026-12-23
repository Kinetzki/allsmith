import { backend } from "../shared/ipc/backend";
import { Icon } from "../shared/icons/Icon";
import { dismissAgentChange, undo, useSession } from "../shared/state/session";
import { Button, IconButton } from "../shared/ui";
import { attempt } from "./shell";

/** Says what an agent is doing or just did, and offers the way back. */
export function AgentBanner() {
  const running = useSession((state) => state.agentRunning);
  const change = useSession((state) => state.agentChange);
  const canUndo = useSession(({ snapshot }) => snapshot?.undo?.actor === "agent" && snapshot.revision === change?.revision);
  if (running !== null) {
    return (
      <div className="ap-agent" role="status">
        <Icon name="agent" />
        <p title={running}>
          An agent is running <strong>{running}</strong>. Your changes wait until it ends.
        </p>
        <Button onClick={() => void attempt(backend.change.cancelTransaction)}>Stop it</Button>
      </div>
    );
  }
  if (!change) return null;
  return (
    <div className="ap-agent" role="status">
      <Icon name="agent" />
      <p title={change.label}>
        An agent changed the project: <strong>{change.label}</strong>
      </p>
      {canUndo && (
        <Button icon="undo" onClick={() => void attempt(undo)}>
          Undo
        </Button>
      )}
      <IconButton icon="close" label="Dismiss" onClick={dismissAgentChange} />
    </div>
  );
}
