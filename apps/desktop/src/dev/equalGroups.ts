import type { Board, Channel, Channels, Component, Project } from "../shared/contract";
import { compareNames } from "../shared/flat/listing";
import { refusal } from "./refusal";
import { componentsOn, footprintOf } from "./standing";

const nameOf = ({ id }: Component) => `component:${id}`;

/** Groups with the same footprints as these components. The stand-in does not compare what is wired to what. */
export function equalGroups(project: Project, board: Board, components: string[]): Channels {
  const all = componentsOn(project, board)
    .filter(({ footprint }) => footprint !== null)
    .toSorted((a, b) => compareNames(a.reference, b.reference));
  const chosen = components.map((name) => {
    const component = all.find((one) => nameOf(one) === name);
    if (!component) throw refusal("NOT_FOUND", `${name} is not on this board`, { what: "component", id: name });
    return component;
  });
  const padsOf = ({ footprint }: Component) => footprintOf(project, footprint)?.pads.length ?? 0;
  const [main, ...others] = chosen.toSorted((a, b) => padsOf(b) - padsOf(a));
  if (!main) throw refusal("INVALID_ARGS", "this needs at least 1 component, and there is none", { field: "components" });

  const free = all.filter((component) => !chosen.includes(component));
  const takeLike = ({ footprint }: Component) => {
    const index = free.findIndex((component) => component.footprint === footprint);
    return index < 0 ? undefined : free.splice(index, 1)[0];
  };
  const found: Channels = { main: nameOf(main), groups: [], unlike: [], not_chosen: [] };
  for (let first = takeLike(main); first; first = takeLike(main)) {
    const pairs = [[main, first] as const, ...others.map((own) => [own, takeLike(own)] as const)];
    const whole = pairs.flatMap(([own, like]) => (like ? [[own, like] as const] : []));
    const lack = pairs.find(([, like]) => !like);
    if (!lack) found.groups.push(groupOf(whole));
    else found.unlike.push({ items: [nameOf(first)], what: first.reference, reason: `has nothing like ${lack[0].reference}` });
  }
  return found;
}

const groupOf = (pairs: (readonly [Component, Component])[]): Channel => ({
  pairs: pairs.map(([own, like]) => [nameOf(own), nameOf(like)]),
  differences: pairs
    .filter(([own, like]) => own.value !== like.value)
    .map(([own, like]) => ({
      items: [nameOf(like), nameOf(own)],
      what: like.reference,
      reason: `is ${like.value}, and ${own.reference} is ${own.value}`,
    })),
});
