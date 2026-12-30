import type { RenderedNote, RenderedSheet, RenderedView } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";
import { Section } from "../../../shared/ui";
import { namesInWords } from "../../../shared/units/count";
import { selectItem, type SheetItem } from "../editor";

interface Problem {
  /** What can be done about it is in the settings of this one, or of the sheet if it is missing. */
  item?: SheetItem;
  text: string;
}

const LONGEST_NOTE = 40;

/** Views that cannot be drawn, dimensions without a value, notes that point to nothing, and parts that are left out. */
export function DanglingList({ sheet }: { sheet: RenderedSheet | undefined }) {
  const problems = sheet ? problemsOf(sheet) : [];
  if (problems.length === 0) return null;
  return (
    <Section title={`Needs attention (${problems.length})`}>
      <ul className="dw-dangling-list">
        {problems.map(({ item, text }) => (
          <li key={`${item?.id} ${text}`}>
            <button type="button" onClick={() => selectItem(item ?? null)}>
              <Icon name="error" size={14} />
              <span>{text}</span>
            </button>
          </li>
        ))}
      </ul>
    </Section>
  );
}

function problemsOf({ views, notes, parts_list: list }: RenderedSheet): Problem[] {
  const numbers = views.flatMap(({ outcome }) => (outcome.type === "drawn" ? (outcome.part_numbers?.numbers ?? []) : []));
  const numbered = new Set(numbers.map(({ name }) => name));
  return [
    ...views.flatMap((view) => problemsIn(view, numbered)),
    ...lostNotes(notes),
    ...(list?.problem ? [{ text: `Parts list: ${list.problem}` }] : []),
    ...(list?.left_out.length ? [{ text: `No room in the parts list for ${namesInWords(list.left_out)}` }] : []),
  ];
}

/** A part needs its number only once, in whichever view shows it. */
function problemsIn({ id, name, outcome }: RenderedView, numbered: Set<string>): Problem[] {
  const item = { type: "view", id } as const;
  if (outcome.type === "failed") return [{ item, text: `${name}: ${outcome.reason}` }];
  const { dimensions, notes, part_numbers: numbers } = outcome;
  const unnumbered = numbers?.left_out.filter((part) => !numbered.has(part)) ?? [];
  return [
    ...dimensions.flatMap(({ id, outcome }): Problem[] =>
      outcome.type === "dangling" ? [{ item: { type: "dimension", id }, text: `Dimension in ${name}: ${outcome.reason}` }] : [],
    ),
    ...lostNotes(notes),
    ...(numbers?.problem ? [{ item, text: `Part numbers in ${name}: ${numbers.problem}` }] : []),
    ...(unnumbered.length > 0 ? [{ item, text: `No part number in ${name} for ${namesInWords(unnumbered)}` }] : []),
  ];
}

const lostNotes = (notes: RenderedNote[]): Problem[] =>
  notes.flatMap(({ id, text, problem }) => {
    const named = text.length > LONGEST_NOTE ? `${text.slice(0, LONGEST_NOTE - 1).trimEnd()}…` : text;
    return problem === null ? [] : [{ item: { type: "note", id }, text: `Note "${named}": ${problem}` }];
  });
