import { useState } from "react";

import type { LeftOutStatement, ModelInFile, ModelSource, PickedModels, RefusedModel } from "../../../shared/contract";
import { useFirstOnes } from "../../../shared/flat/useFirstOnes";
import { type Failure, sentence } from "../../../shared/ipc/failure";
import { ElectricInput, Facts, Select } from "../../../shared/ui";
import { AskingDialog } from "./AskingDialog";
import { ModelNotes } from "./ModelNotes";

/** What was typed, by the names in the file, which can be any words. Nothing for what cannot be read. */
type Typed = ReadonlyMap<string, number | undefined>;

interface FileDialogProps {
  picked: PickedModels;
  /** The value of the component, which is often the name of the part. */
  value: string;
  action: string;
  failure: Failure | null;
  onGive(source: ModelSource): void;
  onCancel(): void;
}

/** Chooses one of the simulation models in a file, with the numbers that it needs. */
export function FileDialog({ picked, value, failure, onGive, ...rest }: FileDialogProps) {
  const { path, models: { models, refused, left_out } } = picked;
  const [entry, setEntry] = useState(() => clearChoice(models, value));
  const [typed, setTyped] = useState<Typed>(new Map());
  const model = models.find(({ name }) => name === entry);
  const values = model && valuesFor(model, typed);
  const input = (name: string) => ({
    label: name,
    unit: "",
    value: typed.get(name),
    onChange: (number: number | undefined) => setTyped((before) => new Map(before).set(name, number)),
    onEmpty: () => setTyped((before) => new Map([...before].filter(([other]) => other !== name))),
  });
  return (
    <AskingDialog
      {...rest}
      title={`Simulation models in ${path.slice(path.lastIndexOf("\\") + 1)}`}
      width="medium"
      isReady={values !== undefined}
      failure={failure}
      onSubmit={() => values && onGive({ type: "file", path, entry, values })}
    >
      {models.length > 0 ? (
        <Select label="Simulation model" value={entry} options={optionsFrom(models)} onChange={setEntry} />
      ) : (
        <p>No simulation model in this file can be used.</p>
      )}
      {model && <Facts facts={[["Pins", model.pins.join(", ")]]} />}
      {model && <ModelNotes notes={model.notes} />}
      {model?.needs.map((name) => (
        <ElectricInput key={`${entry} ${name}`} {...input(name)} hint="The file does not say this number." />
      ))}
      {model && Object.keys(model.presets).length > 0 && <h4>Numbers that can be changed</h4>}
      {model &&
        Object.entries(model.presets).map(([name, preset]) => (
          <ElectricInput key={`${entry} ${name}`} {...input(name)} placeholder={preset} />
        ))}
      <NotTaken refused={refused} leftOut={left_out} />
    </AskingDialog>
  );
}

/** Pieces of another model hardly ever stand for a part by themselves. */
const optionsFrom = (models: ModelInFile[]) =>
  models
    .toSorted((a, b) => Number(a.is_used_by_others) - Number(b.is_used_by_others))
    .map(({ name, is_used_by_others }) => ({
      value: name,
      label: name,
      ...(is_used_by_others && { group: "Pieces of the others" }),
    }));

/** The one that is called like the part, or the only one. Otherwise somebody has to choose. */
function clearChoice(models: ModelInFile[], value: string): string {
  const whole = models.filter(({ is_used_by_others }) => !is_used_by_others);
  const named = whole.find(({ name }) => name.toLowerCase() === value.trim().toLowerCase());
  return (named ?? (whole.length === 1 ? whole[0] : undefined))?.name ?? "";
}

/** Of what was typed, only what this model knows. Nothing as long as a number is missing or cannot be read. */
function valuesFor({ needs, presets }: ModelInFile, typed: Typed): Record<string, number> | undefined {
  const known = [...typed].filter(([name]) => needs.includes(name) || Object.hasOwn(presets, name));
  const areReadable = known.every((pair): pair is [string, number] => pair[1] !== undefined);
  return areReadable && needs.every((need) => typed.has(need)) ? Object.fromEntries(known) : undefined;
}

const ONLY_BY_ITSELF = "Only matters when the file is simulated by itself.";

function NotTaken({ refused, leftOut }: { refused: RefusedModel[]; leftOut: LeftOutStatement[] }) {
  const all = [
    ...refused.map(({ model, statement, reason, line }) => ({ what: model ?? statement, why: sentence(reason), line })),
    ...leftOut.map(({ statement, line }) => ({ what: statement, why: ONLY_BY_ITSELF, line })),
  ];
  const { shown, rest } = useFirstOnes(all, "lines");
  if (all.length === 0) return null;
  return (
    <>
      <h4>Not taken from the file</h4>
      <div className="ci-long-list">
        <table className="ui-table" aria-label="Not taken from the file">
          <thead>
            <tr>
              <th>What</th>
              <th>Why</th>
              <th className="ui-number">Line</th>
            </tr>
          </thead>
          <tbody>
            {shown.map(({ what, why, line }, index) => (
              <tr key={index}>
                <td>{what}</td>
                <td>{why}</td>
                <td className="ui-number">{line}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {rest}
    </>
  );
}
