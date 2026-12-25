import { useMemo } from "react";

import type { Component, Pin } from "../../../shared/contract";
import { compareNames } from "../../../shared/flat/listing";
import { NetTable } from "../../../shared/flat/NetTable";
import { symbolOf } from "../model/items";
import { type OpenPage, requestFor } from "../model/open";

/** The pins of a component, also those on other pages, and what they are connected to. */
export function PinNets({ open, component }: { open: OpenPage; component: Component }) {
  const symbol = symbolOf(open.project, component.symbol);
  const pins = useMemo(() => inOrder(symbol?.units.flatMap((unit) => unit.pins) ?? []), [symbol]);
  const rows = pins.map(({ number, name }) => ({
    item: `pin:${component.id}:${number}`,
    number,
    name,
    note: component.pins[number]?.type === "unused" ? "Left open" : undefined,
  }));
  return <NetTable title="Pins" request={requestFor(open)} rows={rows} />;
}

/** Each number once, although a symbol can show it in several places (A200). */
const inOrder = (pins: Pin[]): Pin[] =>
  [...new Map(pins.map((pin) => [pin.number, pin])).values()].toSorted((a, b) => compareNames(a.number, b.number));
