import type { NamedNumber } from "../contract";

export type Numbers = readonly NamedNumber[];

/** `isUnfinished` means that something is still to come, which is no mistake as long as somebody types. */
export type Result = { ok: true; value: number } | { ok: false; reason: string; isUnfinished: boolean };

/** Units, functions and limits are those of the session, which has the last word on what a formula gives. */
const LONGEST = 500;
/** Parentheses, functions, signs and powers inside one another. */
const DEEPEST = 50;

/** In millimetres or degrees. */
const UNITS = new Map([
  ["mm", 1],
  ["deg", 1],
  ["cm", 10],
  ["m", 1000],
  ["in", 25.4],
  ["mil", 0.0254],
]);

const DEGREE = Math.PI / 180;

const OF_ONE = new Map<string, (value: number) => number>([
  ["abs", Math.abs],
  ["sqrt", Math.sqrt],
  ["sin", (angle) => Math.sin(angle * DEGREE)],
  ["cos", (angle) => Math.cos(angle * DEGREE)],
  ["tan", (angle) => Math.tan(angle * DEGREE)],
  ["asin", (sine) => Math.asin(sine) / DEGREE],
  ["acos", (cosine) => Math.acos(cosine) / DEGREE],
  ["atan", (tangent) => Math.atan(tangent) / DEGREE],
  // Halves go away from zero. `Math.round` alone takes -2.5 to -2.
  ["round", (value) => Math.sign(value) * Math.round(Math.abs(value))],
  ["floor", Math.floor],
  ["ceil", Math.ceil],
]);

const OF_MANY = new Map<string, (a: number, b: number) => number>([
  ["min", Math.min],
  ["max", Math.max],
]);

/** An `e` belongs to a number only with digits behind it. The last group is anything that no formula has. */
export const TOKEN =
  /((?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?)|(\p{Alphabetic}[\p{Alphabetic}\d_]*)|([-+*/^(),])|\P{White_Space}/gu;

interface Token {
  kind: "number" | "name" | "sign";
  text: string;
}

class Mistake extends Error {
  readonly isUnfinished: boolean;

  constructor(reason: string, isUnfinished = false) {
    super(reason);
    this.isUnfinished = isUnfinished;
  }
}

/** What a formula gives. Lengths are in millimetres and angles in degrees. */
export function workOut(formula: string, numbers: Numbers): Result {
  try {
    return { ok: true, value: read(tokensOf(formula), numbers) };
  } catch (cause) {
    if (cause instanceof Mistake) return { ok: false, reason: cause.message, isUnfinished: cause.isUnfinished };
    throw cause;
  }
}

function tokensOf(formula: string): Token[] {
  if ([...formula].length > LONGEST) throw new Mistake(`A formula can have at most ${LONGEST} characters.`);
  const tokens = [...formula.matchAll(TOKEN)].map(([text, number, name, sign]): Token => {
    if (number !== undefined) return { kind: "number", text };
    if (name !== undefined) return { kind: "name", text };
    if (sign !== undefined) return { kind: "sign", text };
    throw new Mistake(`"${text}" cannot be part of a formula.`);
  });
  if (tokens.length === 0) throw new Mistake("Enter a formula.", true);
  return tokens;
}

function read(tokens: Token[], numbers: Numbers): number {
  let at = 0;
  let depth = 0;

  const takeSign = (...wanted: string[]): string | undefined => {
    const token = tokens[at];
    if (token?.kind !== "sign" || !wanted.includes(token.text)) return undefined;
    at += 1;
    return token.text;
  };

  const unexpected = (token: Token): Mistake => {
    if (token.text === ",") return new Mistake("Use a dot for decimals.");
    const before = tokens[tokens.indexOf(token) - 1];
    return new Mistake(`"${token.text}" is not expected ${before ? `after "${before.text}"` : "at the beginning"}.`);
  };

  const deeper = (inner: () => number): number => {
    if (depth === DEEPEST) throw new Mistake("The formula is nested too deeply.");
    depth += 1;
    const value = inner();
    depth -= 1;
    return value;
  };

  function sum(): number {
    let value = product();
    for (let sign = takeSign("+", "-"); sign; sign = takeSign("+", "-")) {
      const other = product();
      value = finite(sign === "+" ? value + other : value - other);
    }
    return value;
  }

  function product(): number {
    let value = signed();
    for (let sign = takeSign("*", "/"); sign; sign = takeSign("*", "/")) {
      const other = signed();
      value = sign === "*" ? finite(value * other) : divided(value, other);
    }
    return value;
  }

  function signed(): number {
    const sign = takeSign("+", "-");
    if (!sign) return power();
    const value = deeper(signed);
    return sign === "-" ? -value : value;
  }

  function power(): number {
    const base = withUnit();
    return takeSign("^") ? finite(base ** deeper(signed)) : base;
  }

  function withUnit(): number {
    const [first, sign, second, name] = tokens.slice(at, at + 4);
    const isFraction = first?.kind === "number" && sign?.text === "/" && second?.kind === "number";
    const size = name && UNITS.get(name.text);
    if (isFraction && size !== undefined) {
      // `1/2 in` is half an inch, as in every field for a length.
      at += 4;
      return finite(divided(Number(first.text), Number(second.text)) * size);
    }
    const value = primary();
    const unit = tokens[at];
    if (unit?.kind !== "name") return value;
    if (first?.kind !== "number" && first?.text !== "(") throw unexpected(unit);
    const scale = UNITS.get(unit.text);
    if (scale === undefined) {
      throw new Mistake(`"${unit.text}" is no unit. Use mm, cm, m, in, mil or deg, or put a sign such as * before it.`);
    }
    at += 1;
    return finite(value * scale);
  }

  function primary(): number {
    const token = tokens[at];
    if (!token) throw new Mistake("The formula ends too early.", true);
    at += 1;
    if (token.kind === "number") return finite(Number(token.text));
    if (token.kind === "name") return takeSign("(") ? call(token.text) : numberCalled(token.text);
    if (token.text !== "(") throw unexpected(token);
    const value = deeper(sum);
    close();
    return value;
  }

  function numberCalled(name: string): number {
    const value = name === "pi" ? Math.PI : numbers.find((number) => number.name === name)?.value;
    if (value === undefined) throw new Mistake(`There is no number called "${name}".`);
    return value;
  }

  function call(name: string): number {
    const ofOne = OF_ONE.get(name);
    const ofMany = OF_MANY.get(name);
    if (!ofOne && !ofMany) throw new Mistake(`There is no function called "${name}".`);
    let value = deeper(sum);
    if (ofMany) while (takeSign(",")) value = ofMany(value, deeper(sum));
    if (takeSign(",")) throw new Mistake(`"${name}" takes one number.`);
    close();
    return finite(ofOne ? ofOne(value) : value);
  }

  function close(): void {
    if (takeSign(")")) return;
    const token = tokens[at];
    throw token ? unexpected(token) : new Mistake("A parenthesis is not closed.", true);
  }

  const value = sum();
  const rest = tokens[at];
  if (rest) throw unexpected(rest);
  // Without this, `-0` would be shown with its sign.
  return value + 0;
}

function divided(top: number, bottom: number): number {
  if (bottom === 0) throw new Mistake("The formula divides by zero.");
  return finite(top / bottom);
}

function finite(value: number): number {
  if (!Number.isFinite(value)) throw new Mistake("The result is not a number, or too large.");
  return value;
}

/** Where the formula begins in the text of a field, or nothing while that is a plain number. */
export function startOf(text: string): number | undefined {
  return /^\s*=/.exec(text)?.[0].length;
}

/** The formula in the text of a field, or nothing while that is a plain number. */
export function formulaIn(text: string): string | undefined {
  const start = startOf(text);
  return start === undefined ? undefined : text.slice(start).trim();
}

const WHOLE = 1e-6;

/** A count can come from a division, which is not always exact. Gives NaN for what is no count. */
export function countIn(result: number): number {
  const whole = Math.round(result);
  return Math.abs(result - whole) <= WHOLE && whole >= 0 ? whole + 0 : Number.NaN;
}
