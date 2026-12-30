import type { DisplayUnits, ShapePlace } from "../contract";
import { type Failure, fieldReason } from "../ipc/failure";
import { LONGEST_ORIGIN } from "../model/limits";
import { useIsThere } from "../state/useIsThere";
import { AngleProperty, LengthProperty, PercentProperty, TextProperty } from "../ui";
import { correctShape, type ShapeEdit, type ShownShape } from "./corrections";

const AXES = ["X", "Y", "Z"];

interface ExactPlaceProps {
  shown: ShownShape;
  units: DisplayUnits;
  /** Hears of a refusal when its field is gone. */
  onLost(failure: Failure): void;
}

/** The place of a 3D shape in numbers, as KiCad counts them, and for one from a file where it comes from. */
export function ExactPlace({ shown, units, onLost }: ExactPlaceProps) {
  const isThere = useIsThere();
  const { index, shape } = shown;
  const correct = async (edit: ShapeEdit, label: string) => {
    const failure = await correctShape(shown, edit, label);
    if (!failure || isThere()) return failure && fieldReason(failure);
    onLost(failure);
    return undefined;
  };
  const setNumber = (field: keyof ShapePlace, axis: number, label: string) => (value: number) =>
    correct(({ offset, rotation, scale }) => {
      const place: ShapePlace = { offset, rotation, scale };
      return { type: "place_shape", index, place: { ...place, [field]: place[field].with(axis, value) } };
    }, label);
  const describe = (words: { source: string } | { license: string }, label: string) =>
    correct(({ origin }) => {
      const { source, license } = origin?.type === "file" ? origin : { source: "", license: "" };
      return { type: "describe_shape", index, source, license, ...words };
    }, label);
  return (
    <div className="sh-exact">
      {AXES.map((axis, number) => (
        <LengthProperty
          key={axis}
          label={`Offset ${axis}`}
          units={units}
          value={shape.offset[number]}
          send={setNumber("offset", number, "Move 3D shape")}
        />
      ))}
      {AXES.map((axis, number) => (
        <AngleProperty
          key={axis}
          label={`Turn ${axis}`}
          value={shape.rotation[number]}
          send={setNumber("rotation", number, "Turn 3D shape")}
        />
      ))}
      {AXES.map((axis, number) => (
        <PercentProperty
          key={axis}
          label={`Scale ${axis}`}
          value={shape.scale[number]}
          send={setNumber("scale", number, "Scale 3D shape")}
        />
      ))}
      {shape.origin?.type === "file" && (
        <>
          <TextProperty
            label="Source"
            value={shape.origin.source}
            maxLength={LONGEST_ORIGIN}
            hint="Such as the address of the page that has it."
            send={(source) => describe({ source }, "Change source of 3D shape")}
          />
          <TextProperty
            label="License"
            value={shape.origin.license}
            maxLength={LONGEST_ORIGIN}
            hint="What it allows, such as CC BY 4.0."
            send={(license) => describe({ license }, "Change license of 3D shape")}
          />
        </>
      )}
    </div>
  );
}
