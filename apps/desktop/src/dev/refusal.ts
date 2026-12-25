import type { SessionError } from "../shared/contract";

/** What the app throws for a command that it does not carry out. */
export const refusal = (
  code: SessionError["code"],
  message: string,
  details: SessionError["details"] = null,
): SessionError => ({ code, message, details });
