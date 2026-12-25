import { afterEach, describe, expect, it } from "vitest";

import { component, ITEMS, onPage } from "../../../../test/support/electronics";
import { Handling, mainPage } from "../../../../test/support/handling";
import { symbolFrom } from "../../../dev/library";
import type { Project, UnitPlace } from "../../../shared/contract";
import { UPRIGHT } from "../../../shared/flat/hold";
import { session } from "../../../shared/state/session";
import { componentTool, NO_COMPONENT, nextUnit, type PlacingComponent } from "./component";

const LM358 = "Amplifier_Operational:LM358";
const RESISTOR: PlacingComponent = { ...NO_COMPONENT, chosen: { symbol: "Device:R", units: 1 } };
const AT = { page: ITEMS.mainPage, at: [50.8, 50.8] } as const satisfies Partial<UnitPlace>;
/** One amplifier was placed already. */
const AMPLIFIER: PlacingComponent = { chosen: { symbol: LM358, units: 3 }, hold: UPRIGHT, begun: { ...AT, at: [50.8, 50.8] } };

/** An LM358 called U7, of which these units stand on the page. The first one is where the last click was. */
const withUnits = (...units: number[]) => (project: Project) => {
  const { id } = symbolFrom(project, LM358);
  const places = units.map((unit) => onPage(ITEMS.mainPage, 50.8 * unit, 50.8, unit));
  project.circuits[0]?.components.push(component("u7", "U7", { symbol: id, units: places }));
};

const holding = (state: PlacingComponent, prepare?: (project: Project) => void) =>
  new Handling<PlacingComponent>((now, context) => componentTool(now, context, undefined), state, mainPage(prepare));

afterEach(() => session.set({ pending: 0 }));

describe("placing a component", () => {
  it("needs one from the library first", () => {
    const hand = holding(NO_COMPONENT).press(10, 10);
    expect([hand.sent, hand.tool.hint]).toEqual([[], "Choose a component."]);
  });

  it("puts it on the grid, turned and mirrored in the project's order, and has another one in hand", () => {
    const hand = holding(RESISTOR);
    expect(hand.tool.hint).toBe("Click where R goes. R turns it, X mirrors it.");
    hand.key("r").key("x").press(10.3, 10.2, `pin:${ITEMS.r1}:1`);
    expect(hand.sent).toEqual([
      {
        steps: [
          {
            type: "add_components",
            components: [
              {
                symbol: "Device:R",
                reference: null,
                value: null,
                footprint: null,
                page: ITEMS.mainPage,
                at: [10.16, 10.16],
                turn: 90,
                mirrored: true,
                unit: 1,
              },
            ],
          },
        ],
        label: "Place component",
      },
    ]);
    hand.press(20.32, 10.16).press(20.32, 10.16, undefined, true);
    expect(hand.sent).toHaveLength(2);
    expect(hand.state.chosen).toEqual(RESISTOR.chosen);
    expect(hand.key("Escape").state).toEqual(NO_COMPONENT);
  });

  it("goes on with the next unit of the same component", () => {
    const hand = holding(AMPLIFIER, withUnits(1));
    expect(hand.tool.hint).toBe("Click where U7B goes. R turns it, X mirrors it.");
    hand.press(63.5, 50.8);
    expect(hand.sent).toEqual([
      {
        steps: [
          { type: "place", component: "u7", unit: 2, page: ITEMS.mainPage, at: [63.5, 50.8], turn: 0, mirrored: false },
        ],
        label: "Place unit",
      },
    ]);
    expect(hand.state.begun).toEqual(AMPLIFIER.begun);
  });

  it.each<[string, number[], number | undefined]>([
    ["the third when two are there", [1, 2], 3],
    ["one that was left out", [1, 3], 2],
    ["the first of another component when all are there", [1, 2, 3], undefined],
    ["the first of another component when the last one is gone, for example after an undo", [], undefined],
  ])("chooses %s", (_, units, expected) => {
    const found = nextUnit(mainPage(withUnits(...units)), AMPLIFIER);
    expect([found.component?.id, found.unit]).toEqual(expected ? ["u7", expected] : [undefined, 1]);
  });

  it("takes no other component that stands in the same place", () => {
    const open = mainPage(({ circuits }) => {
      circuits[0]?.components.push(component("r7", "R7", { units: [onPage(ITEMS.mainPage, 50.8, 50.8)] }));
    });
    expect(nextUnit(open, AMPLIFIER)).toEqual({ unit: 1 });
  });

  it("waits with the next unit until the last one is there, but not with the next resistor", () => {
    session.set({ pending: 1 });
    expect(holding(AMPLIFIER, withUnits(1)).press(63.5, 50.8).sent).toEqual([]);
    expect(holding(RESISTOR).press(63.5, 50.8).sent).toHaveLength(1);
  });
});
