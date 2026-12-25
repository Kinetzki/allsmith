import { useState } from "react";

import type { Minimums, NamedClass, Rules } from "../../../shared/contract";
import { freeName } from "../../../shared/model/freeName";
import { Button, CountProperty, ErrorNote, LengthProperty } from "../../../shared/ui";
import { correct } from "../corrections";
import { DEFAULT_CLASS } from "../model/netClasses";
import { netsOf } from "../model/nets";
import type { OpenBoard } from "../model/open";
import { ClassFields } from "./ClassFields";
import { NamedClassFields } from "./NamedClassFields";

const SMALLEST: [name: Exclude<keyof Minimums, "spokes">, label: string][] = [
  ["clearance", "Distance"],
  ["track_width", "Track width"],
  ["via_diameter", "Via diameter"],
  ["hole", "Hole"],
  ["ring", "Copper around holes"],
  ["copper_to_edge", "Copper to edge"],
  ["copper_to_hole", "Copper to hole"],
  ["hole_to_hole", "Hole to hole"],
];

/** What copper and holes must keep to, for the whole board and for the nets of each class. */
export function RulesTab({ project, board }: OpenBoard) {
  const { rules } = board;
  const { minimum, classes } = rules;
  const [refusal, setRefusal] = useState<string>();
  const set = (changed: Partial<Rules>, label = "Change rules") =>
    correct(board.id, [{ type: "set_rules", rules: { ...rules, ...changed } }], label);
  const setClasses = (next: NamedClass[], label?: string) => set({ classes: next }, label);
  const change = async (next: NamedClass[], label: string) => setRefusal(await setClasses(next, label));
  const claimed = new Set(classes.flatMap(({ nets }) => nets));
  const free = netsOf(project, board).filter((net) => !claimed.has(net));

  return (
    <div className="bd-settings">
      <fieldset className="bd-columns">
        <legend>Smallest values</legend>
        {SMALLEST.map(([name, label]) => (
          <LengthProperty
            key={name}
            label={label}
            units={project.units}
            value={minimum[name]}
            send={(next) => set({ minimum: { ...minimum, [name]: next } })}
          />
        ))}
        <CountProperty
          label="Spokes of a pad"
          value={minimum.spokes}
          send={(spokes) => set({ minimum: { ...minimum, spokes } })}
        />
      </fieldset>
      <fieldset>
        <legend>{DEFAULT_CLASS}</legend>
        <p>For all nets that are in no other class.</p>
        <ClassFields values={rules.default} units={project.units} send={(next) => set({ default: next })} />
      </fieldset>
      {classes.map((named, index) => (
        <NamedClassFields
          // What was typed belongs to one class, and these change their places when one is taken away.
          key={`${index} of ${classes.length}`}
          named={named}
          units={project.units}
          free={free}
          send={(next, label) => setClasses(classes.with(index, next), label)}
          onTakeOut={(net) => {
            const nets = named.nets.filter((other) => other !== net);
            void change(classes.with(index, { ...named, nets }), "Change nets of class");
          }}
          onDelete={() => void change(classes.toSpliced(index, 1), `Delete class ${named.name}`)}
        />
      ))}
      {refusal && <ErrorNote>{refusal}</ErrorNote>}
      <div>
        <Button
          icon="insert"
          onClick={() =>
            void change([...classes, { name: freeName("Class", classes), class: rules.default, nets: [] }], "Add class")
          }
        >
          Add class
        </Button>
      </div>
    </div>
  );
}
