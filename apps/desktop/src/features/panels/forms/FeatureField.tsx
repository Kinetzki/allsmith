import type {
  AxisRef,
  BodyId,
  BodyOperation,
  DisplayUnits,
  Feature,
  FeatureId,
  HoleDepth,
  PartState,
  ShapeRef,
} from "../../../shared/contract";
import { AxisField } from "../../../shared/fields/AxisField";
import { FaceField, refuseUnlessRound } from "../../../shared/fields/FaceField";
import { type PlaneDraft, PlaneField } from "../../../shared/fields/PlaneField";
import { ShapesField } from "../../../shared/fields/ShapesField";
import type { IsLost } from "../../../shared/fields/useLostShapes";
import type { FormulaSlot } from "../../../shared/formula/following";
import type { HoleNumbers } from "../../../shared/model/screws";
import { AngleInput, Checkbox, CountInput, LengthInput, Select, TextInput } from "../../../shared/ui";
import { BodiesField, BodyField } from "./BodyField";
import { type Draft, type FieldSpec, REPEATABLE } from "./definitions";
import { type EndDraft, ExtrudeEndField } from "./ExtrudeFields";
import { HoleDepthField } from "./HoleFields";
import { CopiesField, type MotionDraft, MotionField } from "./MotionField";
import { OperationField } from "./OperationField";
import { OptionalLengthField } from "./OptionalLengthField";
import { RepeatedField } from "./RepeatedField";
import { ScrewField } from "./ScrewField";
import { type SecondRowDraft, SecondRowField } from "./SecondRowField";
import { type SecondDraft, SecondSizeField } from "./SecondSizeField";
import { StepsField } from "./StepsField";

interface FeatureFieldProps {
  spec: FieldSpec;
  value: unknown;
  onChange(value: unknown): void;
  /** What all fields have, for one that decides about others too. */
  draft: Draft;
  onFill(values: Draft): void;
  /** The steps this one may refer to. */
  earlier: Feature[];
  bodies: BodyId[];
  /** Where the points of every sketch are. */
  points: PartState["sketch_points"] | undefined;
  units: DisplayUnits;
  /** The formula for the number in this place of the step. */
  formulaAt(place: string): FormulaSlot;
  isLost: IsLost | undefined;
  error?: string;
  /** What the session refused within the value, if it named that. */
  failedPart?: string;
  /** Whether clicks in the 3D view go to this field first. */
  autoPick: boolean;
}

/** Shows the control for one parameter. The casts mirror the value types in `definitions.ts`. */
export function FeatureField(props: FeatureFieldProps) {
  const { spec, value, onChange, draft, onFill, earlier, bodies, points, units, formulaAt, isLost, error, failedPart, autoPick } = props;
  const { label } = spec;
  const common = { label, onChange, error };
  switch (spec.type) {
    case "step":
      return (
        <Select
          {...common}
          value={(value as string | undefined) ?? ""}
          options={earlier
            .filter(({ kind }) => spec.accepts.includes(kind.type))
            .map(({ id, name }) => ({ value: id, label: name }))}
        />
      );
    case "steps":
      return (
        <StepsField
          {...common}
          noun="sketch"
          isOrdered
          value={value as string[]}
          options={earlier.filter(({ kind }) => spec.accepts.includes(kind.type))}
        />
      );
    case "length":
      return (
        <LengthInput
          {...common}
          hint={spec.hint}
          units={units}
          value={value as number | undefined}
          formula={formulaAt(spec.key)}
        />
      );
    case "angle":
      return <AngleInput {...common} value={value as number | undefined} formula={formulaAt(spec.key)} />;
    case "count":
      return <CountInput {...common} value={value as number | undefined} formula={formulaAt(spec.key)} />;
    case "flag":
      return <Checkbox {...common} value={value as boolean} />;
    case "text":
      return <TextInput {...common} value={value as string} />;
    case "optional_text":
      return (
        <TextInput
          {...common}
          hint={spec.hint}
          value={(value as string | null) ?? ""}
          onChange={(text) => onChange(text === "" ? null : text)}
        />
      );
    case "choice":
      return <Select {...common} value={value as string} options={spec.options} />;
    case "shapes":
      return (
        <ShapesField
          {...common}
          accepts={[spec.accepts]}
          autoPick={autoPick}
          isLost={isLost}
          prompt={`Pick ${spec.accepts}s in the 3D view`}
          value={(value as ShapeRef[]).map((shape) => ({ instance: null, shape }))}
          onChange={(targets) => onChange(targets.map(({ shape }) => shape))}
        />
      );
    case "axis":
      return <AxisField {...common} value={value as AxisRef | undefined} {...{ earlier, points, units, isLost }} />;
    case "plane":
      return (
        <PlaneField
          {...common}
          value={value as PlaneDraft}
          formulaAt={(number) => formulaAt(`${spec.key}.${number}`)}
          {...{ earlier, points, units, isLost, failedPart }}
        />
      );
    case "operation":
      return <OperationField {...common} value={value as BodyOperation} bodies={bodies} features={earlier} />;
    case "body":
      return (
        <BodyField
          {...common}
          value={value as BodyId | null | undefined}
          isOptional={spec.isOptional}
          bodies={bodies}
          features={earlier}
        />
      );
    case "bodies":
      return <BodiesField {...common} value={value as BodyId[]} bodies={bodies} features={earlier} />;
    case "hole_depth":
      return <HoleDepthField {...common} value={value as HoleDepth} {...{ units, formulaAt, failedPart }} />;
    case "hole_style":
      return (
        <ScrewField
          {...common}
          hole={draft as unknown as HoleNumbers}
          onFill={(values) => onFill({ ...values })}
          {...{ units, formulaAt, failedPart }}
        />
      );
    case "extrude_end":
      return <ExtrudeEndField {...common} value={value as EndDraft} {...{ units, formulaAt, isLost, failedPart }} />;
    case "optional_length":
      return (
        <OptionalLengthField
          {...common}
          question={spec.question}
          value={value as number | null}
          units={units}
          formula={formulaAt(spec.key)}
        />
      );
    case "round_face":
      return (
        <FaceField
          {...common}
          value={value as ShapeRef | undefined}
          prompt="Pick the side of a shaft or of a hole"
          refuse={refuseUnlessRound}
          isLost={isLost}
        />
      );
    case "second_size":
      return <SecondSizeField {...common} value={value as SecondDraft} {...{ units, formulaAt, isLost, failedPart }} />;
    case "repeated":
      return (
        <RepeatedField
          {...common}
          value={value as FeatureId[]}
          options={earlier.filter(({ kind }) => REPEATABLE.includes(kind.type))}
          failedPart={failedPart}
        />
      );
    case "second_row":
      return (
        <SecondRowField
          {...common}
          value={value as SecondRowDraft}
          initial={spec.initial}
          {...{ earlier, points, units, formulaAt, isLost, failedPart }}
        />
      );
    case "motion":
      return (
        <MotionField
          {...common}
          value={value as MotionDraft}
          {...{ earlier, points, units, formulaAt, isLost, failedPart }}
        />
      );
    case "copies":
      return (
        <CopiesField {...common} value={value as number | null} isMany={spec.isMany} formula={formulaAt(spec.key)} />
      );
  }
}
