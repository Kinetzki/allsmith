import type { Circuit, NetName, Place, Project } from "../../../shared/contract";
import { netNames } from "../../../shared/flat/netNames";
import { pinsIn } from "../../../shared/flat/pins";
import { backend } from "../../../shared/ipc/backend";

export const textOf = (place: Place): string => ("net" in place ? place.net : place.pin);

/** The net that has this name, or else the pin that is written like this, such as `U1.3`. */
export function placeFrom(text: string, project: Project, circuit: Circuit): Place {
  if (netNames(project, circuit).includes(text)) return { net: text };
  const pin = pinNamed(text, project, circuit);
  return pin ? { pin } : { net: text };
}

/** The name of a pin that is written large or small. */
export const pinNamed = (text: string, project: Project, circuit: Circuit): string | undefined =>
  pinsIn(project, circuit).find(({ name }) => name.toLowerCase() === text.toLowerCase())?.name;

/** The net of a pin that was clicked. */
export async function netAt(pin: string, project: Project, circuit: Circuit): Promise<NetName | undefined> {
  const items = pinsIn(project, circuit).flatMap(({ name, item }) => (name === pin ? [item] : []));
  const [net] = await netsOf(items, circuit);
  return net ?? undefined;
}

/**
 * What a net can be called in a test setup. One that nobody has named could get another name with the next change, so
 * one of its pins stands for it (A308).
 */
export async function lastingPlace(net: NetName, project: Project, circuit: Circuit): Promise<Place> {
  if (netNames(project, circuit).includes(net)) return { net };
  const pins = pinsIn(project, circuit);
  const nets = await netsOf(pins.map(({ item }) => item), circuit);
  const pin = pins[nets.indexOf(net)];
  return pin ? { pin: pin.name } : { net };
}

async function netsOf(items: string[], { id, pages }: Circuit): Promise<(NetName | null)[]> {
  const [page] = pages;
  return page ? backend.query.nets({ type: "page", circuit: id, page: page.id }, items) : [];
}
