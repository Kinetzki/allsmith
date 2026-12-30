import type {
  Cable,
  CableFit,
  Circuit,
  Component,
  KnownPlug,
  PlugName,
  PlugPin,
  Project,
} from "../shared/contract";
import { compareNames } from "../shared/flat/listing";
import { componentOf } from "./drafting";
import { find } from "./lists";
import { netOnPage } from "./nets";

/** The worst first. */
const FITS: CableFit[] = ["supply_on_ground", "different", "unnamed", "one_side", "same", "open"];

const looksLikePlug = ({ symbols }: Project, { reference, symbol }: Component): boolean =>
  /^(J|P|CN|CON)\d*$/i.test(reference) || !!find(symbols, symbol).source?.startsWith("Connector");

/** Everything that looks like a plug, circuit by circuit. */
export const plugsIn = (project: Project): KnownPlug[] =>
  project.circuits.flatMap(({ id: circuit, components }) =>
    components
      .filter((component) => looksLikePlug(project, component))
      .toSorted((a, b) => compareNames(a.reference, b.reference))
      .map(({ id, reference, value }) => ({ circuit, component: id, reference, value })),
  );

/** What a cable between two plugs would connect, about as the app sees it. Here a net without a name is none. */
export function cableBetween(project: Project, one: PlugName, other: PlugName, isReversed: boolean): Cable {
  const [first, second] = [one, other].map((name) => {
    const circuit = find(project.circuits, name.circuit);
    return { circuit, component: componentOf(circuit, name.component) };
  });
  if (!first || !second) throw new Error("A cable has two ends.");
  const [own, others] = [first, second].map(({ circuit, component }) => pinsOf(project, circuit, component));
  const wires = pairsOf(own ?? [], isReversed ? (others ?? []).toReversed() : (others ?? []), isReversed).map(
    ([a = null, b = null]) => ({ fit: fitOf([a, first.circuit], [b, second.circuit]), one: a, other: b }),
  );
  return {
    wires: wires.toSorted((a, b) => FITS.indexOf(a.fit) - FITS.indexOf(b.fit)),
    no_plugs: [first, second].flatMap(({ component }) => (looksLikePlug(project, component) ? [] : component.reference)),
  };
}

function pinsOf(project: Project, circuit: Circuit, component: Component): PlugPin[] {
  const { units } = find(project.symbols, component.symbol);
  const pins = component.units.flatMap(({ unit, page }) =>
    (units[unit - 1]?.pins ?? []).map(({ number }) => ({
      number,
      net: netOnPage(project, { type: "page", circuit: circuit.id, page }, `pin:${component.id}:${number}`),
    })),
  );
  return pins.toSorted((a, b) => compareNames(a.number, b.number));
}

function pairsOf(one: PlugPin[], other: PlugPin[], byPlace: boolean): (PlugPin | undefined)[][] {
  if (byPlace) return Array.from({ length: Math.max(one.length, other.length) }, (_, index) => [one[index], other[index]]);
  const numbers = [...new Set([...one, ...other].map(({ number }) => number))].toSorted(compareNames);
  return numbers.map((number) => [one, other].map((pins) => pins.find((pin) => pin.number === number)));
}

type End = [pin: PlugPin | null, circuit: Circuit];

function fitOf(...ends: [End, End]): CableFit {
  const nets = ends.flatMap(([pin, circuit]) => (pin?.net ? [{ net: pin.net, circuit }] : []));
  const [one, other] = nets;
  if (!one) return "open";
  if (!other) return "one_side";
  const grounds = nets.filter(({ net }) => /gnd/i.test(net));
  if (grounds.length === 2) return "same";
  const feeds = ({ net, circuit }: (typeof nets)[number]) =>
    circuit.pages.some(({ supplies }) => supplies.some((supply) => supply.net === net));
  if (grounds.length === 1) return nets.some((end) => !grounds.includes(end) && feeds(end)) ? "supply_on_ground" : "different";
  return ownName(one.net) === ownName(other.net) ? "same" : "different";
}

/** Without the page in front of it. */
const ownName = (net: string) => net.split("/").at(-1)?.toLowerCase();
