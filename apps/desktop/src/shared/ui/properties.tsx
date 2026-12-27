import { createContext, type KeyboardEvent, type ReactNode, useContext, useEffect, useRef, useState } from "react";

import type { DisplayUnits } from "../contract";
import {
  AngleInput,
  Checkbox,
  CountInput,
  ElectricInput,
  LengthInput,
  type Option,
  PercentInput,
  type QuantityInputProps,
  Select,
  TextInput,
  type TextInputProps,
} from "./inputs";

const DIFFERENT = "Different ones";

/** Sends the new value. Resolves to the reason when it is refused. */
export type Send<T> = (value: T) => Promise<string | undefined>;

/** Hears of a refusal that its field cannot tell any more, because the user has gone on to something else. */
export const LateRefusals = createContext<(reason: string) => void>(() => undefined);

/** In milliseconds. What stood in a field for a shorter time cannot have been read. */
const READING_TIME = 1000;

/**
 * Tells whoever listens for late refusals when the one that is `shown` goes away with its field before anybody can have
 * read it. The result does the same for one that comes when the field is gone.
 */
function useLateRefusal(label: string | undefined, shown: string | undefined): (refusal: string | undefined) => void {
  const tell = useContext(LateRefusals);
  const tellOf = (refusal: string | undefined) =>
    refusal !== undefined && tell(label ? `${label}: ${refusal}` : refusal);
  const isThere = useRef(false);
  const leave = useRef(() => {});
  useEffect(() => {
    const since = performance.now();
    leave.current = () => void (performance.now() - since < READING_TIME && tellOf(shown));
  }, [shown]);
  useEffect(() => {
    isThere.current = true;
    return () => {
      isThere.current = false;
      leave.current();
    };
  }, []);
  return (refusal) => void (!isThere.current && tellOf(refusal));
}

interface PropertyInput<T> {
  value: T | undefined;
  onChange(value: T | undefined): void;
  error: string | undefined;
  /** Sends this at once, as if it had been typed. */
  onChoose(value: T): void;
  /** What was refused, until something else is typed. */
  refused: Refused<T> | undefined;
}

interface Refused<T> {
  value: T;
  /** Sends it once more, in another way. */
  retry(send: Send<T>): void;
}

interface PropertyProps<T> {
  label: string;
  /** Nothing when several things differ in it. */
  value: T | undefined;
  send: Send<T>;
  isLeftFor?: ((next: EventTarget | null) => boolean) | undefined;
  children(input: PropertyInput<T>): ReactNode;
}

interface Edit<T> {
  /** Nothing while what was typed cannot be read. */
  value: T | undefined;
  isSent?: boolean;
  refusal?: string;
}

/**
 * Something that is corrected where it is shown. It is sent when the input is left or Enter is pressed, and what was
 * typed stays until the project has it. After a refusal it stays with the reason. Escape takes it back.
 */
function Property<T extends string | number | null>(props: PropertyProps<T>) {
  const { label, value, send, isLeftFor = () => true, children } = props;
  const [edit, setEdit] = useState<Edit<T>>();
  const tellLate = useLateRefusal(label, edit?.refusal);
  const latestSend = useRef(send);
  useEffect(() => {
    latestSend.current = send;
  });

  const submit = async (wanted: T, how: Send<T> = latestSend.current) => {
    const sent: Edit<T> = { value: wanted, isSent: true };
    setEdit(sent);
    const refusal = await how(wanted);
    tellLate(refusal);
    const answered = refusal === undefined ? undefined : { value: wanted, refusal };
    // Something else can have been typed in the meantime.
    setEdit((latest) => (latest === sent ? answered : latest));
  };

  const finish = () => {
    if (!edit || edit.isSent || edit.value === undefined) return;
    const wanted = withoutSpaces(edit.value);
    // When several things differ, an empty input looks as if nothing had been typed.
    if (wanted === (value === undefined ? "" : value)) setEdit(undefined);
    else void submit(wanted);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (!isInput(event.target)) return;
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      finish();
    } else if (event.key === "Escape") {
      if (!edit) return event.target.blur();
      // Otherwise the dialog around it would close as well.
      event.preventDefault();
      setEdit(undefined);
    }
  };

  return (
    <div
      onKeyDown={onKeyDown}
      // What was refused is not tried again on its own.
      onBlur={({ relatedTarget }) => edit?.refusal === undefined && isLeftFor(relatedTarget) && finish()}
    >
      {children({
        value: edit ? edit.value : value,
        onChange: (next) => setEdit({ value: next }),
        error: edit?.refusal,
        onChoose: (chosen) => void submit(chosen),
        refused: refusedIn(edit, (wanted, how) => void submit(wanted, how)),
      })}
    </div>
  );
}

function refusedIn<T>(edit: Edit<T> | undefined, submit: (value: T, send: Send<T>) => void): Refused<T> | undefined {
  if (edit?.refusal === undefined || edit.value === undefined) return undefined;
  const { value } = edit;
  return { value, retry: (send) => submit(value, send) };
}

type TextPropertyLooks = "label" | "hint" | "autoFocus" | "maxLength" | "placeholder" | "suggestions" | "hasLines";

interface TextPropertyProps extends Pick<TextInputProps, TextPropertyLooks> {
  /** Nothing when several things differ in it. */
  value: string | undefined;
  send: Send<string>;
  /** Below the input: another way to come to a value, which it hands over. */
  chooser?(onChoose: (value: string) => void): ReactNode;
  /** Below the reason of a refusal: what else can be done with what was typed. */
  remedy?(refused: Refused<string>): ReactNode;
  /** Whether what was typed is sent when the focus goes there. It is not when a click there fills in something else. */
  isLeftFor?(next: EventTarget | null): boolean;
}

export const TextProperty = ({ value, send, placeholder, chooser, remedy, isLeftFor, ...rest }: TextPropertyProps) => (
  <Property label={rest.label} {...{ value, send, isLeftFor }}>
    {({ value: shown = "", onChange, error, onChoose, refused }) => (
      <>
        <TextInput
          {...rest}
          value={shown}
          onChange={onChange}
          error={error}
          placeholder={value === undefined ? DIFFERENT : placeholder}
        />
        {chooser && <div className="ui-chooser">{chooser(onChoose)}</div>}
        {refused && remedy?.(refused)}
      </>
    )}
  </Property>
);

interface QuantityPropertyProps {
  label: string;
  /** Nothing when several things differ in it. */
  value: number | undefined;
  send: Send<number>;
  hint?: string;
}

interface QuantityShown extends QuantityPropertyProps {
  children(input: QuantityInputProps): ReactNode;
}

const QuantityProperty = ({ value, send, children, ...rest }: QuantityShown) => (
  <Property label={rest.label} value={value} send={send}>
    {({ value: shown, onChange, error }) =>
      children({ ...rest, value: shown, onChange, error, placeholder: value === undefined ? DIFFERENT : undefined })
    }
  </Property>
);

export const LengthProperty = ({ units, ...rest }: QuantityPropertyProps & { units: DisplayUnits }) => (
  <QuantityProperty {...rest}>{(input) => <LengthInput {...input} units={units} />}</QuantityProperty>
);

interface OptionalPropertyProps {
  label: string;
  /** Empty when nobody knows it. */
  value: number | null;
  send: Send<number | null>;
  hint?: string;
  /** In place of a value, as long as there is none. */
  placeholder: string;
}

interface OptionalShown extends OptionalPropertyProps {
  children(input: QuantityInputProps): ReactNode;
}

/** A value that need not be known. Emptying the input says so. */
const OptionalProperty = ({ value, send, children, ...rest }: OptionalShown) => (
  <Property label={rest.label} value={value} send={send}>
    {({ value: shown, onChange, error }) =>
      children({ ...rest, value: shown ?? undefined, onChange, onEmpty: () => onChange(null), error })
    }
  </Property>
);

export const OptionalLengthProperty = ({ units, ...rest }: OptionalPropertyProps & { units: DisplayUnits }) => (
  <OptionalProperty {...rest}>{(input) => <LengthInput {...input} units={units} />}</OptionalProperty>
);

export const ElectricProperty = ({ unit, ...rest }: QuantityPropertyProps & { unit: string }) => (
  <QuantityProperty {...rest}>{(input) => <ElectricInput {...input} unit={unit} />}</QuantityProperty>
);

export const OptionalElectricProperty = ({ unit, ...rest }: OptionalPropertyProps & { unit: string }) => (
  <OptionalProperty {...rest}>{(input) => <ElectricInput {...input} unit={unit} />}</OptionalProperty>
);

export const AngleProperty = (props: QuantityPropertyProps) => (
  <QuantityProperty {...props}>{(input) => <AngleInput {...input} />}</QuantityProperty>
);

export const CountProperty = (props: QuantityPropertyProps) => (
  <QuantityProperty {...props}>{(input) => <CountInput {...input} />}</QuantityProperty>
);

export const PercentProperty = (props: QuantityPropertyProps) => (
  <QuantityProperty {...props}>{(input) => <PercentInput {...input} />}</QuantityProperty>
);

interface Choice<T> {
  /** Why the latest one was refused. */
  refusal: string | undefined;
  choose(value: T): void;
}

/** For what is sent at a click. What is shown changes when the project has. */
export function useChoice<T>(send: Send<T>, label?: string): Choice<T> {
  const [isSent, setSent] = useState(false);
  const [refusal, setRefusal] = useState<string>();
  const tellLate = useLateRefusal(label, refusal);
  const choose = async (next: T) => {
    if (isSent) return;
    setSent(true);
    setRefusal(undefined);
    const reason = await send(next);
    tellLate(reason);
    setRefusal(reason);
    setSent(false);
  };
  return { refusal, choose: (next: T) => void choose(next) };
}

interface SelectPropertyProps<T extends string> {
  label: string;
  /** Nothing when several things differ in it. */
  value: T | undefined;
  options: readonly Option<T>[];
  send: Send<T>;
  hint?: string;
}

export function SelectProperty<T extends string>({ value, options, send, ...rest }: SelectPropertyProps<T>) {
  const { refusal, choose } = useChoice(send, rest.label);
  const several: Option<T | "">[] = [{ value: "", label: DIFFERENT }];
  return (
    <Select<T | "">
      {...rest}
      value={value ?? ""}
      options={value === undefined ? [...several, ...options] : options}
      onChange={(next) => next !== "" && choose(next)}
      error={refusal}
    />
  );
}

interface CheckPropertyProps {
  label: string;
  /** Nothing when several things differ in it. */
  value: boolean | undefined;
  send: Send<boolean>;
}

export function CheckProperty({ label, value, send }: CheckPropertyProps) {
  const { refusal, choose } = useChoice(send, label);
  return (
    <div>
      <Checkbox label={label} value={value} onChange={choose} />
      {refusal && (
        <p className="ui-field-error" role="alert">
          {refusal}
        </p>
      )}
    </div>
  );
}

/** Those around a text are typed by mistake, and nobody would see why two names are not the same. */
const withoutSpaces = <T extends string | number | null>(value: T): T =>
  typeof value === "string" ? (value.trim() as T & string) : value;

const isInput = (target: EventTarget): target is HTMLElement =>
  target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;
