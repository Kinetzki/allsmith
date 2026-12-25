import type { CircuitSymbol, SymbolEdit } from "../../../shared/contract";
import { LONGEST_NAME, LONGEST_TEXT } from "../../../shared/model/limits";
import { Facts, TextProperty } from "../../../shared/ui";
import { correctSymbol, type OnFailure } from "./corrections";

type Texts = Omit<Extract<SymbolEdit, { type: "set_texts" }>, "type">;

export function SymbolDetails({ symbol, onFailure }: { symbol: CircuitSymbol; onFailure: OnFailure }) {
  const { id, source, footprint, ...texts } = symbol;
  const correct = correctSymbol(id, onFailure);
  const set = (text: keyof Texts) => (value: string) =>
    correct(({ prefix, value: usual, description, datasheet }) => {
      const now: Texts = { prefix, value: usual, description, datasheet };
      return [{ type: "set_texts", ...now, [text]: value }];
    }, `Change ${text} of symbol`);
  return (
    <>
      <TextProperty
        label="Prefix"
        value={texts.prefix}
        hint="In front of the number in a reference, such as R."
        maxLength={LONGEST_NAME}
        send={set("prefix")}
      />
      <TextProperty
        label="Value"
        value={texts.value}
        hint="What a new component starts with."
        maxLength={LONGEST_TEXT}
        send={set("value")}
      />
      <TextProperty
        label="Description"
        value={texts.description}
        maxLength={LONGEST_TEXT}
        hasLines
        send={set("description")}
      />
      <TextProperty label="Data sheet" value={texts.datasheet} maxLength={LONGEST_TEXT} send={set("datasheet")} />
      <Facts
        facts={[
          ["Comes from", source ?? "This project"],
          ["Proposes", footprint ?? "No footprint"],
        ]}
      />
    </>
  );
}
