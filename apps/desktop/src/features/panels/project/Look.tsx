import { type CSSProperties, useEffect, useId, useRef, useState } from "react";

import { type Material, materials, type ModelRef, type Part, type PartId } from "../../../shared/contract";
import { LONGEST_NAME } from "../../../shared/model/limits";
import { listedAs } from "../../../shared/model/materials";
import { correctInTurn } from "../../../shared/state/corrections";
import { session, useProject } from "../../../shared/state/session";
import { Button, DensityInput, Facts, Section, Select, TextInput, useChoice } from "../../../shared/ui";
import { formatDensity } from "../../../shared/units/weight";
import { useWeight, weightFacts } from "./weight";

/** Of a part without one. */
const GRAY = "#adb5bf";

const COLORS: readonly [name: string, color: string][] = [
  ["White", "#f1f1ee"],
  ["Black", "#2b2d31"],
  ["Red", "#c8352b"],
  ["Orange", "#e8781e"],
  ["Yellow", "#ecc21f"],
  ["Green", "#3a9a4a"],
  ["Blue", "#2a72c8"],
  ["Purple", "#7c4ab3"],
];

/** The color of a part, what it is made of, and what it weighs. */
export const Look = ({ part }: { part: Part }) => (
  <Section title="Color and material">
    <div className="pn-form">
      <ColorField part={part} />
      <MaterialField label="Material" part={part} />
    </div>
    <PartWeight part={part} />
  </Section>
);

/** A command always sets both, so the other one is taken from the project as it is by then. */
async function changeLook(id: PartId, change: Pick<Part, "color"> | Pick<Part, "material">): Promise<string | undefined> {
  const failure = await correctInTurn(
    () => {
      const latest = session.get().snapshot?.project.parts.find((part) => part.id === id);
      if (!latest) return undefined;
      const [before, { color, material }] = [latest, { ...latest, ...change }];
      const isSame = color === before.color && JSON.stringify(material) === JSON.stringify(before.material);
      return isSame ? undefined : { type: "set_part_look", part: id, color: color ?? null, material: material ?? null };
    },
    "color" in change ? "Set color" : "Set material",
  );
  return failure?.message;
}

function ColorField({ part: { id, color } }: { part: Part }) {
  const labelId = useId();
  const { refusal, choose } = useChoice((chosen: string | undefined) => changeLook(id, { color: chosen }), "Color");
  const isOwn = color !== undefined && COLORS.every(([, offered]) => offered !== color);
  return (
    <div className="ui-field" role="group" aria-labelledby={labelId}>
      <span className="ui-field-label" id={labelId}>
        Color
      </span>
      <div className="ui-field-control">
        <div className="pn-swatches">
          <Swatch name="No color" color={GRAY} isChosen={color === undefined} onChoose={() => choose(undefined)} />
          {COLORS.map(([name, offered]) => (
            <Swatch key={name} name={name} color={offered} isChosen={offered === color} onChoose={() => choose(offered)} />
          ))}
          <OwnColor color={color ?? GRAY} isChosen={isOwn} onChoose={choose} />
        </div>
        {refusal && (
          <p className="ui-field-error" role="alert">
            {refusal}
          </p>
        )}
      </div>
    </div>
  );
}

interface SwatchProps {
  name: string;
  color: string;
  isChosen: boolean;
  onChoose(): void;
}

const Swatch = ({ name, color, isChosen, onChoose }: SwatchProps) => (
  <button
    type="button"
    className="pn-swatch"
    style={{ "--swatch": color } as CSSProperties}
    aria-label={name}
    aria-pressed={isChosen}
    title={name}
    onClick={onChoose}
  />
);

interface OwnColorProps {
  color: string;
  isChosen: boolean;
  onChoose(color: string): void;
}

/** While its window is open, every color that is tried comes in. Only the last one is meant. */
function OwnColor({ color, isChosen, onChoose }: OwnColorProps) {
  const input = useRef<HTMLInputElement>(null);
  const [tried, setTried] = useState<string>();
  useEffect(() => {
    const { current } = input;
    // React calls every one of them a change.
    const finish = () => {
      if (current) onChoose(current.value);
      setTried(undefined);
    };
    current?.addEventListener("change", finish);
    return () => current?.removeEventListener("change", finish);
  });
  return (
    <label
      className={isChosen ? "pn-swatch pn-own-color pn-chosen" : "pn-swatch pn-own-color"}
      style={{ "--swatch": color } as CSSProperties}
      title="Another color"
    >
      <input
        ref={input}
        type="color"
        aria-label="Another color"
        value={tried ?? color}
        onChange={({ currentTarget }) => setTried(currentTarget.value)}
      />
    </label>
  );
}

const [NOTHING, OWN, ANOTHER] = ["", "own", "another"];

/** Chooses what a part is made of from the list, or lets the user enter it. */
export function MaterialField({ label, part: { id, material } }: { label: string; part: Part }) {
  const [isEntering, setEntering] = useState(false);
  const { refusal, choose } = useChoice((chosen: Material | undefined) => changeLook(id, { material: chosen }), label);
  const listed = material && listedAs(material);
  const group = "Your own";
  const options = [
    { value: NOTHING, label: "Not set" },
    ...materials.map(({ name, group }) => ({ value: name, label: name, group })),
    ...(material && !listed ? [{ value: OWN, label: material.name, group }] : []),
    { value: ANOTHER, label: "Another one…", group },
  ];
  const change = (value: string) => {
    setEntering(value === ANOTHER);
    if (value === NOTHING) return choose(undefined);
    const found = materials.find(({ name }) => name === value);
    if (found) choose({ name: found.name, density: found.density });
  };
  return (
    <>
      <Select
        label={label}
        value={isEntering ? ANOTHER : (listed?.name ?? (material ? OWN : NOTHING))}
        options={options}
        onChange={change}
        error={isEntering ? undefined : refusal}
        hint={material && !isEntering ? formatDensity(material.density) : undefined}
      />
      {isEntering && (
        <OwnMaterial
          of={label}
          material={material}
          onEnter={(entered) => {
            setEntering(false);
            choose(entered);
          }}
          onCancel={() => setEntering(false)}
        />
      )}
    </>
  );
}

interface OwnMaterialProps {
  of: string;
  /** What to begin with. */
  material: Material | undefined;
  onEnter(material: Material): void;
  onCancel(): void;
}

function OwnMaterial({ of, material, onEnter, onCancel }: OwnMaterialProps) {
  const [name, setName] = useState(material?.name ?? "");
  const [density, setDensity] = useState(material?.density);
  const [isSent, setSent] = useState(false);
  const hasName = name.trim() !== "";
  const submit = () => {
    setSent(true);
    if (hasName && density !== undefined) onEnter({ name: name.trim(), density });
  };
  return (
    <form
      className="pn-own-material"
      noValidate
      aria-label={`${of}: another one`}
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
      onKeyDown={(event) => event.key === "Escape" && !event.defaultPrevented && onCancel()}
    >
      <TextInput
        label="Name"
        autoFocus
        maxLength={LONGEST_NAME}
        value={name}
        onChange={setName}
        error={isSent && !hasName ? "Enter a name." : undefined}
      />
      <DensityInput
        label="Density"
        value={density}
        onChange={setDensity}
        error={isSent && density === undefined ? "Enter a density such as 1.24 g/cm³." : undefined}
      />
      <div className="pn-buttons">
        <Button type="submit" variant="primary">
          Use it
        </Button>
        <Button onClick={onCancel}>Cancel</Button>
      </div>
    </form>
  );
}

function PartWeight({ part: { id, material } }: { part: Part }) {
  const units = useProject()?.units ?? "millimeters";
  const model: ModelRef = { type: "part", id };
  const reply = useWeight(model);
  if (!material) return <p className="ui-empty">With a material, its weight is shown here.</p>;
  const facts = weightFacts(reply?.value, units);
  if (facts.length === 0) return null;
  const isPrinted = listedAs(material)?.group === "For 3D printing";
  return (
    <>
      <Facts facts={facts} />
      {isPrinted && <p className="ui-empty">This is the weight of a solid part. A print with a filling is lighter.</p>}
    </>
  );
}
