import { expect, it } from "vitest";

import { pack } from "./messagePack";

it.each<[string, Parameters<typeof pack>[0], number[]]>([
  ["a byte", 5, [0xcc, 5]],
  ["a larger number", 300, [0xcb, 0x40, 0x72, 0xc0, 0, 0, 0, 0, 0]],
  ["a number below nothing", -2, [0xcb, 0xc0, 0, 0, 0, 0, 0, 0, 0]],
  ["a text", "Ω", [0xda, 0, 2, 0xce, 0xa9]],
  ["bytes", new Uint8Array([1, 2]), [0xc6, 0, 0, 0, 2, 1, 2]],
  ["a list", [1, 2], [0xdd, 0, 0, 0, 2, 0xcc, 1, 0xcc, 2]],
  ["a record", { a: 1 }, [0xdf, 0, 0, 0, 1, 0xda, 0, 1, 0x61, 0xcc, 1]],
])("writes %s as MessagePack", (_, value, expected) => {
  expect(pack(value)).toEqual(expected);
});
