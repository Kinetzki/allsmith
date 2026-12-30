import type { DisplayUnits, NamedClass } from "../../../shared/contract";
import { LONGEST_NAME } from "../../../shared/model/limits";
import { Button, IconButton, oncePerDoubleClick, TextProperty } from "../../../shared/ui";
import { ClassFields } from "./ClassFields";

interface NamedClassFieldsProps {
  named: NamedClass;
  units: DisplayUnits;
  copperLayers: number;
  /** Nets that are in no class yet. */
  free: string[];
  /** Resolves to the reason when it is refused. */
  send(next: NamedClass, label?: string): Promise<string | undefined>;
  onTakeOut(net: string): void;
  onDelete(): void;
}

/** A class with a name, its values and its nets. */
export function NamedClassFields({ named, free, send, onTakeOut, onDelete, ...board }: NamedClassFieldsProps) {
  const { name, class: values, nets } = named;
  return (
    <fieldset>
      <legend>{name}</legend>
      <TextProperty
        label="Name"
        value={name}
        maxLength={LONGEST_NAME}
        send={(next) => send({ ...named, name: next }, "Rename class")}
      />
      <ClassFields {...board} values={values} send={(next) => send({ ...named, class: next })} />
      {nets.length > 0 && (
        <ul className="bd-nets" aria-label={`Nets of ${name}`}>
          {nets.map((net) => (
            <li key={net}>
              {net}
              <IconButton
                icon="close"
                label={`Take ${net} out of ${name}`}
                onClick={oncePerDoubleClick(() => onTakeOut(net))}
              />
            </li>
          ))}
        </ul>
      )}
      <TextProperty
        label="Add a net"
        value=""
        suggestions={free}
        send={(net) => send({ ...named, nets: [...nets, net] }, "Change nets of class")}
      />
      <div>
        <Button icon="delete" onClick={oncePerDoubleClick(onDelete)}>
          Delete class
        </Button>
      </div>
    </fieldset>
  );
}
