import type { PortStatus, Settings } from "../shared/contract";

const LOWEST = 1024;
const HIGHEST = 65535;

export const isPort = (number: number): boolean => Number.isInteger(number) && number >= LOWEST && number <= HIGHEST;

/** What the app says about its port when nothing is in the way. */
export function portStatus({ agent_access, agent_port }: Settings, key: string): PortStatus {
  const { enabled, number } = agent_port;
  const closed = { enabled, number, error: null, connection: null };
  if (!enabled || !agent_access) return closed;
  const url = `http://127.0.0.1:${number}/mcp`;
  const authorization = `Bearer ${key}`;
  const server = { type: "http", url, headers: { Authorization: authorization } };
  const claude_code = JSON.stringify({ mcpServers: { allsmith: server } }, null, 2);
  const codex = `[mcp_servers.allsmith]\nurl = "${url}"\nhttp_headers = { Authorization = "${authorization}" }`;
  return { ...closed, connection: { url, authorization, claude_code, codex } };
}
