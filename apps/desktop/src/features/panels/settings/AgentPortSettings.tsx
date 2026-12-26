import { useId, useState } from "react";

import type { Connection, PortStatus } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { toFailure } from "../../../shared/ipc/failure";
import { Button, Checkbox, CountProperty, ErrorNote, type Option, Select, useAction } from "../../../shared/ui";
import { CopyButton } from "./CopyButton";

type Program = "claude_code" | "codex" | "other";

const PROGRAMS: Option<Program>[] = [
  { value: "claude_code", label: "Claude Code" },
  { value: "codex", label: "Codex" },
  { value: "other", label: "Another program" },
];

interface AgentPortSettingsProps {
  port: PortStatus;
  /** Whether agents are let in at all. */
  isAllowed: boolean;
  /** Does the work, then shows how things stand, also when it was refused. */
  change(work: () => Promise<unknown>): Promise<void>;
}

/** The address at which agent programs reach the app, and what they have to be told. */
export function AgentPortSettings({ port, isAllowed, change }: AgentPortSettingsProps) {
  const { busy, failure, run } = useAction();
  const { connection } = port;
  const act = (work: () => Promise<unknown>) => {
    if (!busy) void run(() => change(work));
  };
  const open = (enabled: boolean) => act(() => backend.agent.setPortEnabled(enabled));
  const move = async (number: number) => {
    try {
      await change(() => backend.agent.setPortNumber(number));
    } catch (cause) {
      return toFailure(cause).message;
    }
  };
  return (
    <fieldset className="pn-setting">
      <legend>Address for agents</legend>
      <Checkbox label="Let programs connect at an address" value={port.enabled} onChange={open} />
      <p>
        For programs that use MCP over HTTP. They need no command, only the address and the key, and they work on
        whichever project is open here. No other computer can connect.
      </p>
      <CountProperty label="Port" value={port.number} send={move} />
      {port.enabled && !isAllowed && <p>The address stays closed until you let AI agents work on the open project.</p>}
      {port.error && (
        <>
          <ErrorNote>Programs cannot connect. {port.error}</ErrorNote>
          <Button disabled={busy} onClick={() => open(true)}>
            Try again
          </Button>
        </>
      )}
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
      {connection && (
        <>
          <p className="pn-agents-on">Programs can connect now.</p>
          <Instructions connection={connection} />
          <p>
            Whoever has the key can change the open project. Treat it like a password, and keep it out of files that you
            share.
          </p>
          <div className="pn-command">
            <Button disabled={busy} onClick={() => act(backend.agent.renewKey)}>
              Make a new key
            </Button>
            <p>This locks out every program that has the old one.</p>
          </div>
        </>
      )}
    </fieldset>
  );
}

function Instructions({ connection }: { connection: Connection }) {
  const [program, setProgram] = useState<Program>("claude_code");
  return (
    <>
      <Select label="Program" value={program} options={PROGRAMS} onChange={(next) => setProgram(next)} />
      {program === "claude_code" && (
        <Snippet label="Put this into the file .mcp.json in the folder where Claude Code works:" text={connection.claude_code}>
          If the file exists already, add only the part named allsmith. Claude Code reads it when it starts, and asks
          once whether you trust it.
        </Snippet>
      )}
      {program === "codex" && (
        <Snippet label="Add this to the file config.toml in the folder .codex of your user folder:" text={connection.codex}>
          Codex reads it when it starts.
        </Snippet>
      )}
      {program === "other" && (
        <>
          <Snippet label="The address, for MCP over HTTP:" text={connection.url} />
          <Snippet label="The header Authorization, which belongs to every request:" text={connection.authorization} />
        </>
      )}
    </>
  );
}

/** Something to copy into another program. */
function Snippet({ label, text, children }: { label: string; text: string; children?: string | string[] }) {
  const id = useId();
  return (
    <div className="pn-command">
      <label htmlFor={id}>{label}</label>
      <textarea
        id={id}
        className="ui-text-input"
        readOnly
        spellCheck={false}
        rows={text.split("\n").length}
        value={text}
        onFocus={(event) => event.currentTarget.select()}
      />
      <CopyButton text={text}>Copy</CopyButton>
      {children && <p>{children}</p>}
    </div>
  );
}
