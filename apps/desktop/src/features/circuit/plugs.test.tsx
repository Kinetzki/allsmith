import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { openPage } from "../../../test/support/circuitPage";
import { circuit, component, ITEMS, onPage, page } from "../../../test/support/electronics";
import { click } from "../../../test/support/flat";
import { fill, submit, tick } from "../../../test/support/form";
import { settle } from "../../../test/support/open";
import type { FakeBackend } from "../../dev/fakeBackend";
import { id } from "../../dev/sample";
import type { CableFit, CableWire, PlugPin, Project } from "../../shared/contract";

const SENSOR = id(570);
const [OWN, OWN_USB, OTHER, OTHER_USB] = [id(580), id(581), id(582), id(583)];
const REVERSED = "In reverse, so that the first pin meets the last one";

/** Two plugs on the open page, and two in another circuit. */
function withPlugs({ circuits }: Project): void {
  circuits[0]?.components.push(
    component(OWN, "J1", { value: "Cable", units: [onPage(ITEMS.mainPage, 60.96, 120.65)] }),
    component(OWN_USB, "J2", { value: "USB", units: [onPage(ITEMS.mainPage, 76.2, 120.65)] }),
  );
  const components = [component(OTHER_USB, "J1", { value: "USB" }), component(OTHER, "J5", { value: "Cable" })];
  circuits.push(circuit(SENSOR, "Sensor", { pages: [page(id(571), "Main")], components }));
}

const pin = (number: string, net: string | null = null): PlugPin => ({ number, net });
const wire = (fit: CableFit, one: PlugPin | null, other: PlugPin | null): CableWire => ({ fit, one, other });
const WIRES = [
  wire("supply_on_ground", pin("1", "+5V"), pin("1", "GND")),
  wire("different", pin("6", "TX"), pin("6", "RX")),
  wire("unnamed", pin("3", "Net-(J1-Pad3)"), pin("3", "SDA")),
  wire("one_side", pin("4"), pin("4", "SCL")),
  wire("one_side", pin("5", "INT"), null),
  wire("same", pin("2", "GND"), pin("2", "AGND")),
  wire("open", pin("7"), pin("7")),
];

const dialog = () => within(screen.getByRole("dialog", { name: "Compare plugs" }));
const chosen = (label: string) => dialog().getByLabelText<HTMLSelectElement>(label).selectedOptions[0]?.text;
const rows = () => dialog().getAllByRole<HTMLTableRowElement>("row").map(({ cells }) => [...cells].map(({ textContent }) => textContent));
const asked = (fake: FakeBackend) => fake.calls.flatMap(({ command, args }) => (command === "query_cable" ? [args] : []));
const named = (circuit: string, component: string) => ({ circuit, component });

async function openDialog(prepare = withPlugs) {
  const opened = await openPage(prepare);
  opened.fake.on("query_cable", () => ({ wires: WIRES, no_plugs: [] }));
  await submit("Compare plugs…");
  await settle();
  await settle();
  return opened;
}

describe("T-CIRCUITUI-32 comparing two plugs", () => {
  it("T-CIRCUITUI-32 begins with a plug of this circuit and one of the same kind in another", async () => {
    const { fake } = await openDialog();
    expect([chosen("One end"), chosen("Other end")]).toEqual(["J1 (Cable)", "J5 (Cable)"]);
    expect(asked(fake)).toEqual([
      { one: named(ITEMS.circuit, OWN), other: named(SENSOR, OTHER), reversed: false },
    ]);
  });

  it("T-CIRCUITUI-32 shows for every pin what meets there, first what does not fit", async () => {
    await openDialog();
    expect(rows()).toEqual([
      ["", "J1 of Blinker", "J5 of Sensor"],
      ["Supply meets ground", "1", "+5V", "1", "GND"],
      ["Different nets", "6", "TX", "6", "RX"],
      ["Net without a name", "3", "Net-(J1-Pad3)", "3", "SDA"],
      ["Only one side connected", "4", "None", "4", "SCL"],
      ["Only one side connected", "5", "INT", "No pin", ""],
      ["Fits", "2", "GND", "2", "AGND"],
      ["Not connected", "7", "None", "7", "None"],
    ]);
    expect(dialog().getByText("2 do not fit, 3 to check, 1 fits, 1 not connected")).toBeDefined();
  });

  it("T-CIRCUITUI-32 compares others, and in reverse", async () => {
    const { fake } = await openDialog();
    fill("Other end", "J1 (USB)");
    await settle();
    tick(REVERSED);
    await settle();
    const one = named(ITEMS.circuit, OWN);
    const other = named(SENSOR, OTHER_USB);
    expect(asked(fake).slice(1)).toEqual([
      { one, other, reversed: false },
      { one, other, reversed: true },
    ]);
  });

  it("T-CIRCUITUI-32 begins with what is selected, and compares two plugs of one board as well", async () => {
    const { renderer } = await openPage(withPlugs);
    await click(renderer, `unit:${OWN_USB}:1`);
    await submit("Compare plugs…");
    await settle();
    expect([chosen("One end"), chosen("Other end")]).toEqual(["J2 (USB)", "J1 (USB)"]);
    await submit("Done");
    await click(renderer, `unit:${OWN}:1`, { shiftKey: true });
    await submit("Compare plugs…");
    await settle();
    expect(rows()[0]).toEqual(["", "J1 of Blinker", "J2 of Blinker"]);
  });

  it("T-CIRCUITUI-32 waits for the other plug when none is alike", async () => {
    const { fake } = await openDialog((project) => {
      withPlugs(project);
      project.circuits.pop();
    });
    expect(chosen("Other end")).toBe("Choose…");
    expect(dialog().getByText("Choose the plug at the other end of the cable.")).toBeDefined();
    expect([asked(fake), dialog().queryByRole("table")]).toEqual([[], null]);
    fill("Other end", "J2 (USB)");
    await settle();
    expect(asked(fake)).toHaveLength(1);
  });

  it("T-CIRCUITUI-32 says when there are no plugs", async () => {
    await openDialog(() => undefined);
    expect(dialog().getByText(/^This project has no plugs\./)).toBeDefined();
    expect(dialog().queryByLabelText("One end")).toBeNull();
  });

  it("T-CIRCUITUI-32 says why two plugs could not be compared", async () => {
    const { fake } = await openPage(withPlugs);
    fake.refuse("query_cable", { code: "INTERNAL", message: "The app is confused." });
    await submit("Compare plugs…");
    await settle();
    await settle();
    expect(dialog().getByRole("alert").textContent).toBe("The app is confused.");
  });
});
