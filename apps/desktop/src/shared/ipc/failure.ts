import type { ErrorCode, SessionError } from "../contract";

/** A refused or failed operation, as the backend reported it. */
export class Failure extends Error {
  readonly code: ErrorCode;
  readonly details: unknown;

  constructor(error: SessionError) {
    super(sentence(error.message));
    this.name = "Failure";
    this.code = error.code;
    this.details = error.details;
  }
}

export function toFailure(cause: unknown): Failure {
  if (cause instanceof Failure) return cause;
  if (isSessionError(cause)) return new Failure(cause);
  const message = cause instanceof Error ? cause.message : String(cause);
  return new Failure({ code: "INTERNAL", message, details: null });
}

/** The session writes messages without capital and full stop. File names at the start stay as they are. */
export function sentence(text: string): string {
  const started = /^[a-z]+,?\s/.test(text) ? text.charAt(0).toUpperCase() + text.slice(1) : text;
  return /[.!?…]$/.test(started) ? started : `${started}.`;
}

/** The path to the field a validation error points at, such as `feature.kind.radius`, in steps. */
export const failedPath = (failure: Failure | null): string[] => failedField(failure).split(/[.[\]]+/).filter(Boolean);

/** What is wrong with the field, for a place where the user sees which one it is. */
export function fieldReason(failure: Failure): string {
  const [field, { message }] = [failedField(failure), failure];
  if (!field) return message;
  const start = message.indexOf(`${field}: `);
  if (start >= 0) return sentence(message.slice(start + field.length + 2));
  const isSubject = message.toLowerCase().startsWith(`${field} `);
  return isSubject ? sentence(message.slice(field.length + 1)) : message;
}

function failedField(failure: Failure | null): string {
  const details = failure?.details;
  if (typeof details !== "object" || details === null || !("field" in details)) return "";
  return typeof details.field === "string" ? details.field : "";
}

function isSessionError(value: unknown): value is SessionError {
  return typeof value === "object" && value !== null && "code" in value && "message" in value;
}
