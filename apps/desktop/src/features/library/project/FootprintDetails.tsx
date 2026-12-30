import type { DisplayUnits, Footprint } from "../../../shared/contract";
import { LONGEST_TEXT } from "../../../shared/model/limits";
import { ShapesOf } from "../../../shared/shapes/ShapesOf";
import { Facts, OptionalLengthProperty, TextProperty } from "../../../shared/ui";
import { correctFootprint, type OnFailure } from "./corrections";

interface FootprintDetailsProps {
  footprint: Footprint;
  units: DisplayUnits;
  onFailure: OnFailure;
}

export function FootprintDetails({ footprint, units, onFailure }: FootprintDetailsProps) {
  const { id, name, height, description, source } = footprint;
  const correct = correctFootprint(id, onFailure);
  return (
    <>
      <OptionalLengthProperty
        label="Height"
        units={units}
        value={height}
        placeholder="Not known"
        hint="How far the part stands out from the board."
        send={(next) => correct(() => [{ type: "set_height", height: next }], `Set the height of ${name}`)}
      />
      <TextProperty
        label="Description"
        value={description}
        maxLength={LONGEST_TEXT}
        hasLines
        send={(text) => correct(() => [{ type: "set_description", description: text }], "Change description of footprint")}
      />
      <ShapesOf footprint={footprint} units={units} onLost={onFailure} />
      <Facts facts={[["Comes from", source ?? "This project"]]} />
    </>
  );
}
