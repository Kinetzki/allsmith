import type { LibraryItem, SkippedFile } from "../shared/contract";
import { footprint, pad, pin, symbol, unit } from "./library";
import type { FakeLibrary } from "./ownLibrary";

const REGULATOR = "Own:MCP1700";
const HOUSING = "Own:SOT-23_3Pins";

const regulator = (name: string, id: string): LibraryItem => ({
  type: "symbol",
  symbol: {
    ...symbol(
      name,
      "Low quiescent current voltage regulator, 3.3 V, 250 mA",
      [
        unit(
          [
            pin("1", "GND", "power_input", [0, -7.62], 90, 2.54),
            pin("2", "VOUT", "power_output", [10.16, 0], 180, 2.54),
            pin("3", "VIN", "power_input", [-10.16, 0], 0, 2.54),
          ],
          { type: "rectangle", from: [-7.62, -5.08], to: [7.62, 3.81] },
        ),
      ],
      { footprint: HOUSING },
    ),
    id,
  },
});

const housing: LibraryItem = {
  type: "footprint",
  footprint: footprint(HOUSING, "SOT-23, 3 pins, from the data sheet", [
    pad("1", -0.9375, 0.95, [1.475, 0.6]),
    pad("2", -0.9375, -0.95, [1.475, 0.6]),
    pad("3", 0.9375, 0, [1.475, 0.6]),
  ]),
};

const SKIPPED: SkippedFile[] = [
  { file: "Own.kicad_symdir\\Old sensor.kicad_sym", reason: "line 41: a pin has no place" },
];

/** Gives the demo an own library with a damaged file, and a file of KiCad to import. */
export function fillLibrary(library: FakeLibrary): void {
  library.own.push(regulator(REGULATOR, "00000000-0000-4000-8000-000000000900"), housing);
  library.skipped = SKIPPED;
  library.file = {
    parts: [regulator("Own:MCP1703", "00000000-0000-4000-8000-000000000901")],
    left_out: [{ file: "MCP1703.kicad_sym", what: "text boxes", count: 2, line: 88 }],
  };
}
