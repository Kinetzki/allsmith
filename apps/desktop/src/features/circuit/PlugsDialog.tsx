import { useState } from "react";

import type { CableFit, CableWire, Circuit, Component, KnownPlug, PlugPin, Project } from "../../shared/contract";
import { Icon } from "../../shared/icons/Icon";
import type { IconName } from "../../shared/icons/paths";
import { backend } from "../../shared/ipc/backend";
import { useSession } from "../../shared/state/session";
import { useReply } from "../../shared/state/useReply";
import { Button, Checkbox, Dialog, ErrorNote, Select, Settling } from "../../shared/ui";

type Verdict = "wrong" | "doubtful" | "good" | "open";

/** What is said of a wire, by how its ends go together. */
const FITS: Record<CableFit, { verdict: Verdict; words: string }> = {
  supply_on_ground: { verdict: "wrong", words: "Supply meets ground" },
  different: { verdict: "wrong", words: "Different nets" },
  unnamed: { verdict: "doubtful", words: "Net without a name" },
  one_side: { verdict: "doubtful", words: "Only one side connected" },
  same: { verdict: "good", words: "Fits" },
  open: { verdict: "open", words: "Not connected" },
};

const VERDICTS: Record<Verdict, { icon: IconName; one: string; several: string }> = {
  wrong: { icon: "error", one: "does not fit", several: "do not fit" },
  doubtful: { icon: "warning", one: "to check", several: "to check" },
  good: { icon: "check", one: "fits", several: "fit" },
  open: { icon: "skipped", one: "not connected", several: "not connected" },
};

interface PlugsDialogProps {
  project: Project;
  circuit: Circuit;
  /** The components that are selected. */
  selected: Component[];
  onClose(): void;
}

/** Compares what two plugs lead to, as a cable between them would connect it. */
export function PlugsDialog({ project, circuit, selected, onClose }: PlugsDialogProps) {
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  const [chosen, setChosen] = useState<{ one?: string; other?: string }>({});
  const [isReversed, setReversed] = useState(false);

  const found = useReply(String(revision), backend.query.plugs);
  const plugs = found?.value ?? [];
  const plugOf = (id: string | undefined) => plugs.find(({ component }) => component === id);
  const [first, second] = selected.flatMap(({ id }) => plugOf(id) ?? []);
  const one = plugOf(chosen.one) ?? first ?? plugs.find((plug) => plug.circuit === circuit.id) ?? plugs[0];
  const other = plugOf(chosen.other) ?? second ?? likelyPartner(plugs, one);

  const circuitOf = (plug: KnownPlug) => project.circuits.find(({ id }) => id === plug.circuit)?.name ?? "";
  const question = one && other && [revision, one.component, other.component, isReversed].join(" ");
  const reply = useReply(question, async () => {
    if (!one || !other) throw new Error("two plugs are needed");
    const { wires } = await backend.query.cable(nameOf(one), nameOf(other), isReversed);
    return { wires, ends: [one, other].map((plug) => `${plug.reference} of ${circuitOf(plug)}`) };
  });
  const problem = found?.failure ?? reply?.failure;

  const options = plugs.map((plug) => ({
    value: plug.component,
    label: plug.value ? `${plug.reference} (${plug.value})` : plug.reference,
    group: circuitOf(plug),
  }));
  const choice = (label: string, end: "one" | "other", plug: KnownPlug | undefined) => (
    <Select
      label={label}
      value={plug?.component ?? ""}
      options={options}
      onChange={(next) => setChosen({ ...chosen, [end]: next })}
    />
  );

  return (
    <Dialog
      title="Compare plugs"
      width="medium"
      onCancel={onClose}
      actions={
        <Button variant="primary" data-autofocus onClick={onClose}>
          Done
        </Button>
      }
    >
      {!found && <Settling>Looking for plugs…</Settling>}
      {found?.value?.length === 0 && (
        <p>
          This project has no plugs. A component is taken for one if its reference begins with J, P, CN or CON, or if its
          symbol is from a library of connectors.
        </p>
      )}
      {one && (
        <>
          {choice("One end", "one", one)}
          {choice("Other end", "other", other)}
          <Checkbox
            label="In reverse, so that the first pin meets the last one"
            value={isReversed}
            onChange={setReversed}
          />
        </>
      )}
      {one && !other && <p>Choose the plug at the other end of the cable.</p>}
      {other && reply?.value && <Wires {...reply.value} />}
      {problem && <ErrorNote>{problem.message}</ErrorNote>}
    </Dialog>
  );
}

const nameOf = ({ circuit, component }: KnownPlug) => ({ circuit, component });

/** On another board, the plug for the same cable is mostly of the same kind, and often has the same name. */
function likelyPartner(plugs: KnownPlug[], one: KnownPlug | undefined): KnownPlug | undefined {
  const alike = plugs.filter(({ circuit, value }) => circuit !== one?.circuit && value && value === one?.value);
  return alike.find(({ reference }) => reference === one?.reference) ?? alike[0];
}

function Wires({ wires, ends }: { wires: CableWire[]; ends: string[] }) {
  return (
    <>
      <p role="status">{inWords(wires)}</p>
      <div className="ci-long-list">
        <table className="ui-table" aria-label="Pins">
          <thead>
            <tr>
              <th />
              {ends.map((end, index) => (
                <th key={index} colSpan={2}>
                  {end}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {wires.map(({ fit, one, other }, index) => (
              <tr key={index}>
                <td>
                  <Fit fit={fit} />
                </td>
                <End pin={one} />
                <End pin={other} />
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  );
}

function Fit({ fit }: { fit: CableFit }) {
  const { verdict, words } = FITS[fit];
  return (
    <span className={`ci-verdict ci-${verdict}`}>
      <Icon name={VERDICTS[verdict].icon} />
      {words}
    </span>
  );
}

const End = ({ pin }: { pin: PlugPin | null }) => (
  <>
    <td>{pin?.number ?? "No pin"}</td>
    <td>{pin && (pin.net ?? "None")}</td>
  </>
);

/** Such as `2 do not fit, 1 to check, 5 fit`. */
function inWords(wires: CableWire[]): string {
  const counts = Object.entries(VERDICTS).map(([verdict, { one, several }]) => {
    const amount = wires.filter(({ fit }) => FITS[fit].verdict === verdict).length;
    return { amount, words: `${amount} ${amount === 1 ? one : several}` };
  });
  return counts.flatMap(({ amount, words }) => (amount > 0 ? words : [])).join(", ");
}
