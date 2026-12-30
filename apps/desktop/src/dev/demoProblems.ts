import type { Board, Circuit, Problem } from "../shared/contract";
import type { Documents } from "./drawnSample";

type Content = Pick<Problem, "rule" | "title" | "text" | "at" | "items"> & Partial<Problem>;

/** What the app says of a board with two layers whose net classes ask for nothing. */
export const NOT_JUDGED = [
  "currents, because no net class has one",
  "cuts in the ground, because on a board with two layers a net class has to ask for it",
];

/** Lets something be wrong with the sample, to look at it in a browser. What has a note is accepted already. */
export function withProblems(documents: Documents): { documents: Documents; problems: Map<string, Problem[]> } {
  const { circuits, boards } = documents;
  const problems = new Map([
    ...circuits.map((circuit) => [circuit.id, problemsOfCircuit(circuit)] as const),
    ...boards.map((board) => [board.id, problemsOfBoard(board, circuits)] as const),
  ]);
  const remember = <T extends Circuit | Board>(document: T): T => ({
    ...document,
    accepted: (problems.get(document.id) ?? []).flatMap(({ rule, items, note }) =>
      note === null ? [] : [{ rule, items: items.toSorted(), looks: "", note }],
    ),
  });
  return { documents: { ...documents, circuits: circuits.map(remember), boards: boards.map(remember) }, problems };
}

function problemsOfCircuit(circuit: Circuit): Problem[] {
  const page = circuit.pages[0]?.id ?? null;
  const [u1, d1] = [idOf(circuit, "U1"), idOf(circuit, "D1")];
  return [
    problem({
      severity: "warning",
      rule: "endpoint_off_grid",
      title: "Off the grid",
      text: "pin 1 of D1 (K, passive) is off the grid of 1.27 mm",
      page,
      at: [125.73, 171.45],
      items: [`pin:${d1}:1`],
    }),
    problem({
      rule: "pin_not_connected",
      title: "Pin not connected",
      text: "pin 2 of U1 (XTAL1/PB3, bidirectional) is not connected",
      page,
      at: [41.91, 171.45],
      items: [`pin:${u1}:2`],
      note: "Kept free for a button.",
    }),
    problem({
      rule: "power_pin_not_driven",
      title: "Supply pin not fed by a power output",
      text: "nothing feeds pin 8 of U1 (VCC, power input), because the net VCC has no power output and no PWR_FLAG",
      page,
      at: [26.67, 186.69],
      items: [`pin:${u1}:8`],
      note: "The programmer or a battery feeds it.",
    }),
  ];
}

function problemsOfBoard(board: Board, circuits: Circuit[]): Problem[] {
  const circuit = circuits.find(({ id }) => id === board.circuit);
  const pad = (reference: string, index: number) => `pad:component:${idOf(circuit, reference)}:${index}`;
  const via = (net: string) => `via:${board.vias.find((via) => via.net === net)?.id}`;
  const miso = `track:${board.tracks.find(({ net, layer }) => net === "MISO" && layer === "F.Cu")?.id}`;
  const tooClose = { rule: "clearance", title: "Copper too close", layer: "F.Cu", sizes: { measured: 0.87, needed: 1 } };
  const open = { rule: "unconnected_items", title: "Open connection" };
  return [
    problem({
      ...tooClose,
      text: "the via of SCK is 0.87 mm away from the track of MISO, but 1 mm are needed",
      at: [23.4, 11.9],
      items: [via("SCK"), miso],
    }),
    problem({
      ...tooClose,
      text: "the via of MOSI is 0.87 mm away from the track of MISO, but 1 mm are needed",
      at: [23.4, 10.83],
      items: [via("MOSI"), miso],
    }),
    problem({
      ...open,
      text: "pad 2 of C1 (GND) still has to be connected to pad 4 of U1 (GND)",
      at: [17.225, 17],
      items: [pad("C1", 1), pad("U1", 3)],
    }),
    problem({
      ...open,
      text: "pad 1 of D1 (GND) still has to be connected to pad 4 of U1 (GND)",
      at: [25.7875, 6],
      items: [pad("D1", 0), pad("U1", 3)],
      note: "Soldered by hand with a wire.",
    }),
    problem({
      severity: "warning",
      rule: "hole_to_hole",
      title: "Holes too close",
      text: "the hole of the via of SCK is 1.201 mm away from the hole of the via of MISO, but 1.5 mm are needed",
      at: [23.8, 12],
      items: [via("SCK"), via("MISO")],
      sizes: { measured: 1.201, needed: 1.5 },
    }),
  ];
}

const problem = (content: Content): Problem => ({
  severity: "error",
  page: null,
  layer: null,
  sizes: null,
  note: null,
  ...content,
});

/** Goes by the reference, because the sample has new ids whenever it is written again. */
const idOf = (circuit: Circuit | undefined, reference: string) =>
  circuit?.components.find((component) => component.reference === reference)?.id;
