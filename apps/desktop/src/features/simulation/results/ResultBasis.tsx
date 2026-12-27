import type { Basis, ComponentId, NetName, UnreadTolerance, WhyLeftOut } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";
import { Menu, type MenuEntry } from "../../../shared/ui";

/** Turns to something in the schematic. */
export interface WayBack {
  toComponent(id: ComponentId): void;
  /** To a component at this net. */
  toNet(net: NetName): void;
}

const REASONS: Record<WhyLeftOut, string> = {
  no_model: "no simulation model",
  value_unreadable: "its value cannot be read",
};

interface ResultBasisProps {
  basis: Basis;
  /** Tolerances of components that say nothing the app understands. */
  unread: UnreadTolerance[];
  show: WayBack;
}

/** What the circuit was simulated without, or with something that nobody can rely on. Each leads to its component. */
export function ResultBasis({ basis, unread, show }: ResultBasisProps) {
  const leftOut = basis.left_out.map(({ component, reference, reason }) =>
    entry(`${reference}: ${REASONS[reason]}`, () => show.toComponent(component)),
  );
  const generic = basis.models
    .filter(({ origin }) => origin === "generic")
    .flatMap(({ name, components }) =>
      components.map(({ component, reference }) => entry(`${reference}: ${name}`, () => show.toComponent(component))),
    );
  const incomplete = basis.models.filter(({ lacks }) => lacks);
  const lacking = incomplete.flatMap(({ lacks, components }) =>
    components.map(({ component, reference }) =>
      entry(`${reference} lacks ${lacks}`, () => show.toComponent(component)),
    ),
  );
  const old = basis.old_models.map(({ component, reference, model, for_value, value }) =>
    entry(`${reference}: ${model} was chosen for ${for_value}${value && `, not for ${value}`}`, () =>
      show.toComponent(component),
    ),
  );
  const held = basis.held.map((net) => entry(net, () => show.toNet(net)));
  const unreadable = unread.map(({ component, reference, text }) =>
    entry(`${reference}: ${text}`, () => show.toComponent(component)),
  );
  return (
    <>
      <Doubts
        amount={leftOut.length}
        nouns={["part left out", "parts left out"]}
        meaning="The simulation goes without these:"
        entries={leftOut}
      />
      <Doubts
        amount={generic.length}
        nouns={["generic part", "generic parts"]}
        meaning="These behave like any part of their kind:"
        entries={generic}
      />
      <Doubts
        amount={incomplete.length}
        nouns={["incomplete model", "incomplete models"]}
        meaning="Values from the data sheets of these are missing:"
        entries={lacking}
      />
      <Doubts
        amount={old.length}
        nouns={["model of an old value", "models of old values"]}
        meaning="These got another value after their model:"
        entries={old}
      />
      <Doubts
        amount={held.length}
        nouns={["held net", "held nets"]}
        meaning="Nothing holds these at a voltage, so theirs means nothing:"
        entries={held}
      />
      <Doubts
        amount={unreadable.length}
        nouns={["unreadable tolerance", "unreadable tolerances"]}
        meaning="These stayed as drawn. A tolerance is written like 5%:"
        entries={unreadable}
      />
    </>
  );
}

const entry = (label: string, run: () => void): MenuEntry => ({ type: "item", label, run });

interface DoubtsProps {
  amount: number;
  nouns: [one: string, several: string];
  meaning: string;
  entries: MenuEntry[];
}

function Doubts({ amount, nouns: [one, several], meaning, entries }: DoubtsProps) {
  if (amount === 0) return null;
  const title = `${amount} ${amount === 1 ? one : several}`;
  return (
    <Menu
      className="sm-doubts"
      accessibleName={title}
      label={
        <>
          <Icon name="warning" size={14} />
          {title}
          <Icon name="chevron_down" size={12} />
        </>
      }
      entries={[{ type: "item", label: meaning, disabled: true, run: () => undefined }, ...entries]}
      opens="up"
    />
  );
}
