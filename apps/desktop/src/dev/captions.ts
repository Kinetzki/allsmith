import type { Caption, Circuit, CircuitStep, Component, Point, Project, TextPlace, UnitPlace } from "../shared/contract";
import { CAPTIONS, PLACE_OF, placedAt } from "../shared/model/captions";
import { rounded } from "./nets";

export const isCaption = (type: string | undefined): type is Caption => CAPTIONS.some((caption) => caption === type);

/** The texts of units that a step names, without those whose unit it names as well. */
export const captionsAmong = ({ components }: Circuit, items: string[]) =>
  components.flatMap((component) =>
    component.units.flatMap((unit) => {
      const name = `${component.id}:${unit.unit}`;
      const isMeant = (caption: Caption) => items.includes(`${caption}:${name}`) && !items.includes(`unit:${name}`);
      return CAPTIONS.filter(isMeant).map((caption) => ({ component, unit, caption }));
    }),
  );

/** The place seen from the symbol. */
export const captionOf = ({ symbols }: Project, { symbol }: Component, unit: UnitPlace, caption: Caption): TextPlace => {
  const own = symbols.find(({ id }) => id === symbol)?.[PLACE_OF[caption]];
  const place = unit[PLACE_OF[caption]] ?? own;
  if (!place) throw new Error(`The project has no symbol ${symbol}.`);
  return place;
};

/** The symbol sees a place of the page there. It is mirrored back first, and then turned back. */
export function fromPage({ at, turn, mirrored }: Pick<UnitPlace, "at" | "turn" | "mirrored">, [x, y]: Point): Point {
  const [cos, sin] = [Math.cos((turn * Math.PI) / 180), Math.sin((turn * Math.PI) / 180)];
  const [across, up] = [mirrored ? at[0] - x : x - at[0], y - at[1]];
  return [rounded(across * cos + up * sin), rounded(up * cos - across * sin)];
}

/** Moves, turns, hides or puts back a text of a unit. How it is turned is not kept as exactly as in the app. */
export function placeText(
  project: Project,
  component: Component,
  { unit: number, which, at, turn, hidden, reset }: Extract<CircuitStep, { type: "place_text" }>,
): void {
  for (const unit of component.units.filter((one) => one.unit === number)) {
    if (reset) Object.assign(unit, placedAt(which, null));
    if (at === undefined && turn === undefined && hidden === undefined) continue;
    const before = captionOf(project, component, unit, which);
    const place = {
      ...before,
      at: at ? fromPage(unit, at) : before.at,
      angle: turn ?? before.angle,
      hidden: hidden ?? before.hidden,
    };
    Object.assign(unit, placedAt(which, place));
  }
}
