import { useEffect, useMemo } from "react";

import type { Circuit, JobId, NetName, Recorded, SavedSetup, TestSetupId } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { createDocumentMemory } from "../../../shared/state/documentMemory";
import { createProjectMemory } from "../../../shared/state/projectMemory";
import { useSession } from "../../../shared/state/session";
import { useReply } from "../../../shared/state/useReply";
import type { Picked } from "./lines";
import { beginningOf, picksOf, toggled } from "./picks";

const kept = createDocumentMemory<Record<TestSetupId, Picked[]>>();
/** For each simulation, those that it began with. */
const beginnings = createProjectMemory<Picked[]>();

interface Picks {
  picked: Picked[];
  /** Adds something, or takes it away when it is there already. */
  toggle(of: Recorded): void;
}

/** The simulation whose curves are there. */
interface Simulated {
  job: JobId;
  zero: NetName;
  /** Whether the circuit and the test setup still are as they were simulated. */
  isCurrent: boolean;
}

/** Whose curves the user wants to see. Until they choose, those that the test setup begins with. */
export function usePicks(circuit: Circuit, setup: SavedSetup, simulated: Simulated): Picks {
  const chosen = kept.useValue(circuit.id);
  const first = useFirstOf(simulated, useBeginning(circuit, setup, simulated.zero));
  const picked = chosen?.[setup.id] ?? first;
  return { picked, toggle: (of) => kept.set(circuit.id, { ...chosen, [setup.id]: toggled(picked, of) }) };
}

interface Beginning {
  picked: Picked[];
  /** Whether the nets of all pins are known. */
  isComplete: boolean;
}

/** The curves of a simulation go by the names that the nets had then, also when the circuit has others by now. */
function useFirstOf({ job, isCurrent }: Simulated, { picked, isComplete }: Beginning): Picked[] {
  const known = beginnings.useValue(job);
  const isMeant = isCurrent && isComplete;
  useEffect(() => {
    if (isMeant) beginnings.set(job, picked);
  }, [job, isMeant, picked]);
  return isMeant ? picked : (known ?? picked);
}

function useBeginning(circuit: Circuit, setup: SavedSetup, zero: NetName): Beginning {
  const beginning = useMemo(() => beginningOf(setup), [setup]);
  const pins = useMemo(() => beginning.flatMap((one) => ("pin" in one ? one.pin : [])), [beginning]);
  const { nets, isComplete } = useNetsAt(circuit, pins);
  return useMemo(() => {
    const recorded = beginning.flatMap((one): Recorded[] => {
      if ("current" in one) return [one];
      const net = "net" in one ? one.net : nets.get(one.pin);
      return net === undefined || net === zero ? [] : [{ net }];
    });
    return { picked: picksOf(recorded), isComplete };
  }, [beginning, nets, zero, isComplete]);
}

interface NetsAt {
  nets: Map<string, NetName>;
  /** Not while the app is still being asked. */
  isComplete: boolean;
}

/** The nets of pins such as `U1.3`, asked for again after every change. Those that lead nowhere have none. */
function useNetsAt({ id, pages, components }: Circuit, pins: string[]): NetsAt {
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  const page = pages[0]?.id;
  const items = pins.flatMap((pin) => {
    const [reference, number] = splitPin(pin);
    const component = components.find((one) => one.reference === reference);
    return component ? { pin, item: `pin:${component.id}:${number}` } : [];
  });
  const question = page && items.length > 0 ? JSON.stringify([revision, page, items]) : undefined;
  const reply = useReply(question, async () => {
    const request = { type: "page", circuit: id, page: page ?? "" } as const;
    const nets = await backend.query.nets(request, items.map(({ item }) => item));
    return new Map(items.flatMap(({ pin }, index) => (nets[index] ? [[pin, nets[index]] as const] : [])));
  });
  return { nets: reply?.value ?? NO_NETS, isComplete: question === undefined || reply?.question === question };
}

const NO_NETS = new Map<string, NetName>();

/** The number of a pin can contain dots, too. */
function splitPin(pin: string): [reference: string, number: string] {
  const end = pin.indexOf(".");
  return [pin.slice(0, end), pin.slice(end + 1)];
}
