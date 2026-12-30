import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { fitText } from "./fitText";

const EXPORT_FONT = join(
  import.meta.dirname,
  "../../../../../../crates/drawings/drawing-exporter/assets/DejaVuSansCondensed.ttf",
);

/** Reads the height of an H and the widths of all characters from a TrueType font. */
function metricsOf(font: Buffer) {
  const [u16, u32] = [(at: number) => font.readUInt16BE(at), (at: number) => font.readUInt32BE(at)];
  const upTo = (count: number) => Array.from({ length: count }, (_, index) => index);
  const table = (name: string) => {
    const entry = upTo(u16(4)).map((index) => 12 + 16 * index).find((at) => font.toString("latin1", at, at + 4) === name);
    if (entry === undefined) throw new Error(`The font has no table ${name}.`);
    return u32(entry + 8);
  };
  const [cmap, metrics, lastMetric] = [table("cmap"), table("hmtx"), u16(table("hhea") + 34) - 1];
  const advanceOf = (glyph: number) => u16(metrics + 4 * Math.min(glyph, lastMetric));
  const FULL_UNICODE = 12;
  const map = upTo(u16(cmap + 2)).map((index) => cmap + u32(cmap + 8 + 8 * index)).find((at) => u16(at) === FULL_UNICODE);
  if (map === undefined) throw new Error("The font has no map of all its characters.");
  const groups = upTo(u32(map + 12)).map((index) => {
    const at = map + 16 + 12 * index;
    return { first: u32(at), last: u32(at + 4), glyph: u32(at + 8) };
  });
  const H = "H".charCodeAt(0);
  const [glyphOfH = 0] = groups.filter(({ first, last }) => first <= H && H <= last).map(({ first, glyph }) => glyph + H - first);
  return {
    capital: font.readInt16BE(table("glyf") + u32(table("loca") + 4 * glyphOfH) + 8),
    missing: advanceOf(0),
    advances: groups.map(({ first, last, glyph }) => [first, upTo(last - first + 1).map((index) => advanceOf(glyph + index))] as const),
  };
}

describe("fitting text into the title block", () => {
  it("knows the font of the exports", async () => {
    const { capital, missing, advances } = metricsOf(readFileSync(EXPORT_FONT));
    const rows = advances.map(([first, widths]) => `    "${first}": ${JSON.stringify(widths)}`);
    const table = `{\n  "capital": ${capital},\n  "missing": ${missing},\n  "advances": {\n${rows.join(",\n")}\n  }\n}\n`;
    await expect(table).toMatchFileSnapshot("./exportFont.json");
  });

  // The exporter's test t_drawexp_02_long_texts_shrink_and_then_get_cut expects the same.
  it.each([
    ["Bearing cap", "Bearing cap", 36.94],
    ["two\r\nlines", "two lines", 27.55],
    ["Mounting bracket for the front wheel of the trailer, left side", "Mounting bracket for the front wheel of the trailer, left side", 127],
    ["A very long title ".repeat(12), "A very long title A very long title A very long title A very long title …", 126.28],
    ["Кронштейн переднего колеса прицепа, левый, оцинкованный и окрашенный", "Кронштейн переднего колеса прицепа, левый, оцинкованный…", 126.05],
    ["取付ブラケット".repeat(10), `${"取付ブラケット".repeat(8).slice(0, -1)}…`, 125.93],
  ])("fits %j like the exports", (title, shown, width) => {
    const fitted = fitText(title, 5, 127);
    expect(fitted.text).toBe(shown);
    expect(Math.abs(fitted.width - width)).toBeLessThan(0.01);
  });

  it.each(["⌴⊔", "⌵∨"])("T-DRAWUI-11 gives a sign that the font lacks the width of its twin: %s", ([sign, twin]) => {
    const [width, twinWidth] = [sign!, twin!].map((text) => fitText(text, 5, 100).width);
    expect(width).toBe(twinWidth);
    expect(width).not.toBe(fitText("\u{10ffff}", 5, 100).width);
  });

  it("makes text smaller before it cuts it", () => {
    const text = "Mounting bracket";
    const natural = fitText(text, 5, 1000).width;
    const [smaller, cut] = [0.8, 0.3].map((part) => fitText(text, 5, natural * part));
    expect(smaller!.text).toBe(text);
    expect(smaller!.size).toBeCloseTo(4, 9);
    expect(cut!.text).toMatch(/^Mount.*…$/);
    expect(cut!.size).toBeCloseTo(3, 9);
  });
});
