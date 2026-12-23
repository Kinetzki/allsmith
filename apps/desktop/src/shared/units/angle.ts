import { type Parsed, trimmed, withinReach } from "./length";

export function parseAngle(text: string): Parsed {
  const match = /^([+-]?(?:\d+\.?\d*|\.\d+))\s*(?:°|deg)?$/i.exec(text.trim());
  return match ? withinReach(Number(match[1])) : { ok: false, reason: "Enter an angle in degrees, such as 45." };
}

export const formatAngle = (degrees: number) => trimmed(degrees, 3);
