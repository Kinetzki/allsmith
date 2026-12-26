import { useCallback, useEffect, useRef, useState } from "react";

import type { AgentStatus } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { useProject } from "../../../shared/state/session";
import { Checkbox, ErrorNote, useAction } from "../../../shared/ui";
import { AgentPortSettings } from "./AgentPortSettings";
import { CopyButton } from "./CopyButton";

/** The switch that lets agents in, what it does right now, and how to connect an agent. */
export function AgentSettings({ onEnabled }: { onEnabled(enabled: boolean): void }) {
  const [status, setStatus] = useState<AgentStatus>();
  const asked = useRef(0);
  const isOpen = useProject() !== null;
  const { busy, failure, run } = useAction();

  useEffect(() => {
    void run(async () => setStatus(await backend.agent.status()));
  }, [run]);

  const change = useCallback(
    async (work: () => Promise<unknown>) => {
      try {
        await work();
      } finally {
        // Locking agents out works even when the setting cannot be saved.
        asked.current += 1;
        const question = asked.current;
        const next = await backend.agent.status();
        // The answer to a later question knows what has happened since.
        if (question === asked.current) {
          setStatus(next);
          onEnabled(next.enabled);
        }
      }
    },
    [onEnabled],
  );

  const toggle = (enabled: boolean) => {
    if (!busy) void run(() => change(() => backend.agent.setEnabled(enabled)));
  };

  return (
    <>
      <fieldset className="pn-setting">
        <legend>Agent access</legend>
        {status && <Checkbox label="Let AI agents work on the open project" value={status.enabled} onChange={toggle} />}
        <p>
          Agents on this computer can then read and change the project while it is open here. Their changes appear at
          once and can be undone. They stay unsaved until you save, or an agent does, which saves your changes as well.
        </p>
        {status?.listening && <p className="pn-agents-on">Agents can connect to this project now.</p>}
        {status?.error && <ErrorNote>Agents cannot connect. {status.error}</ErrorNote>}
        {failure && <ErrorNote>{failure.message}</ErrorNote>}
        {status?.setup_command ? (
          <div className="pn-command">
            <label htmlFor="agent-command">Run this once to add the project to Claude Code:</label>
            <input
              id="agent-command"
              className="ui-text-input"
              readOnly
              value={status.setup_command}
              onFocus={(event) => event.currentTarget.select()}
            />
            <CopyButton text={status.setup_command}>Copy command</CopyButton>
            <p>For Codex, start the line with codex instead of claude.</p>
          </div>
        ) : (
          <p>
            {isOpen
              ? "There is no command to add this project, because a terminal could run a part of its folder's name. Rename the folder without $, %, ! and quotation marks."
              : "Open a project to see the command that connects an agent to it."}
          </p>
        )}
      </fieldset>
      {status && <AgentPortSettings port={status.port} isAllowed={status.enabled} change={change} />}
    </>
  );
}
