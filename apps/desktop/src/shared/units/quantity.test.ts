import { describe, expect, it } from "vitest";

import { alike, formatQuantity, parseQuantity } from "./quantity";

const plain = (text: string) => text.replaceAll("\u00a0", " ");

describe("measured values", () => {
  it.each([
    [0.0123, "V", "12.3 mV"],
    [4.99999951, "V", "5 V"],
    [999.99999, "V", "1 kV"],
    [-0.0000021, "A", "-2.1 µA"],
    [0.1 + 0.2, "V", "300 mV"],
    [0, "A", "0 A"],
    [-0, "A", "0 A"],
    [3e-16, "A", "0.3 fA"],
    [1_234_567, "Hz", "1.23457 MHz"],
    [0.00025, "s", "250 µs"],
    [1500, "s", "1500 s"],
    [0.0317, "dB", "0.0317 dB"],
    [-45.5, "°", "-45.5°"],
    [1500, "°C", "1500 °C"],
    [0.1, "%", "0.1 %"],
    [6.3e-10, "F", "630 pF"],
    [600_000, "V/s", "0.6 V/µs"],
    [2_500_000_000, "V/s", "2500 V/µs"],
    [290, "", "290"],
    [9.32e-11, "", "93.2 p"],
  ])("writes %d %s with the prefix that suits it", (value, unit, text) => {
    expect(plain(formatQuantity(value, unit))).toBe(text);
  });
});

describe("numbers that are compared with each other", () => {
  it.each([
    ["the same prefix and decimals", [0, 0.5, 1], 1, 0.5, "V", ["0.0 V", "0.5 V", "1.0 V"]],
    ["a prefix for all by the largest", [0, 0.0002, 0.0014], 0.0014, 0.0002, "s", ["0.0 ms", "0.2 ms", "1.4 ms"]],
    ["no decimals without a need", [-180, 0, 180], 180, 90, "°", ["-180°", "0°", "180°"]],
    ["zero without a sign", [-1e-9, 0], 5, 0.1, "V", ["0.0 V", "0.0 V"]],
    ["no decimals when there is only zero", [0], 0, 0, "V", ["0 V"]],
  ])("have %s", (_, values, largest, step, unit, texts) => {
    expect(values.map(alike(largest, step, unit)).map(plain)).toEqual(texts);
  });
});

describe("typed values", () => {
  it.each([
    ["5", "V", 5],
    [" 100 mV ", "V", 0.1],
    ["100\u00a0nA", "A", 1e-7],
    ["-.5v", "V", -0.5],
    ["4.7k", "Ω", 4700],
    ["4k7", "Ω", 4700],
    ["0R1", "Ω", 0.1],
    ["3V3", "V", 3.3],
    ["-3V3", "V", -3.3],
    ["1M", "Ω", 1e6],
    ["1m", "Ω", 1e-3],
    ["10 kohm", "Ω", 10_000],
    ["10k\u2126", "Ω", 10_000],
    ["22u", "s", 22e-6],
    ["22 \u03bcs", "s", 22e-6],
    ["1e-3", "s", 0.001],
    ["1E3 hz", "Hz", 1000],
    ["2.4GHz", "Hz", 2.4e9],
    ["-3 dB", "dB", -3],
    ["-90°", "°", -90],
    ["-90deg", "°", -90],
    ["-40 °C", "°C", -40],
    ["85c", "°C", 85],
    ["0.5%", "%", 0.5],
    ["4p7", "F", 4.7e-12],
    ["0.6MV/s", "V/s", 600_000],
    ["13", "V/s", 13e6],
    ["0.5 V/µs", "V/s", 500_000],
    ["0.3v/us", "V/s", 300_000],
    ["13 V/\u03bcs", "V/s", 13e6],
    ["25 V/ms", "V/s", 25_000],
    ["1.2 V/ns", "V/s", 1.2e9],
    ["290", "", 290],
    ["93.2p", "", 9.32e-11],
  ])("reads %s in %s", (text, unit, value) => {
    expect(parseQuantity(text, unit)).toEqual({ ok: true, value });
  });

  it.each([
    ["", "V", "Enter a value."],
    ["3,3", "V", "Use a dot for decimals."],
    ["five", "V", "Enter a value such as 3.3 V or 100 mV."],
    ["5 A", "V", "Enter a value such as 3.3 V or 100 mV."],
    ["5 x", "A", "Enter a value such as 20 mA or 1.5 A."],
    ["1.5k5", "Ω", "Enter a value such as 330 or 4.7 kΩ."],
    ["5M", "s", "Enter a value such as 10 ms or 0.5."],
    ["3 mdB", "dB", "Enter a value such as -3 or 20."],
    ["1e400", "V", "That number is too large."],
    ["1 V/h", "V/s", "Enter a value such as 0.6 V/µs or 13."],
    ["1 V/µs", "V", "Enter a value such as 3.3 V or 100 mV."],
    ["five", "", "Enter a value such as 5 or 4.7k."],
  ])("does not guess what %j means in %s", (text, unit, reason) => {
    expect(parseQuantity(text, unit)).toEqual({ ok: false, reason });
  });

  it.each([
    [4700, "Ω"],
    [1e-7, "s"],
    [-0.33, "V"],
    [1_234_567, "Hz"],
    [-45.5, "°"],
    [0, "A"],
    [290, ""],
    [1e-9, ""],
    [123_456, "V/s"],
  ])("are read as they are written: %d %s", (value, unit) => {
    expect(parseQuantity(formatQuantity(value, unit, 12), unit)).toEqual({ ok: true, value });
  });
});
