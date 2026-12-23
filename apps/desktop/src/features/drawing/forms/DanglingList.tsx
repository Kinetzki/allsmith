import type { RenderedSheet } from "../../../shared/contract";
import { Icon } from "../../../shared/icons/Icon";
import { Section } from "../../../shared/ui";
import { selectItem, type SheetItem } from "../editor";

/** Views that cannot be drawn and dimensions without a value. */
export function DanglingList({ sheet }: { sheet: RenderedSheet | undefined }) {
  const problems = sheet?.views.flatMap(({ id, name, outcome }): { item: SheetItem; text: string }[] => {
    if (outcome.type === "failed") return [{ item: { type: "view", id }, text: `${name}: ${outcome.reason}` }];
    return outcome.dimensions.flatMap((dimension) =>
      dimension.outcome.type === "dangling"
        ? [
            {
              item: { type: "dimension", id: dimension.id },
              text: `Dimension in ${name}: ${dimension.outcome.reason}`,
            } as const,
          ]
        : [],
    );
  });
  if (!problems?.length) return null;
  return (
    <Section title={`Needs attention (${problems.length})`}>
      <ul className="dw-dangling-list">
        {problems.map(({ item, text }) => (
          <li key={item.id}>
            <button type="button" onClick={() => selectItem(item)}>
              <Icon name="error" size={14} />
              <span>{text}</span>
            </button>
          </li>
        ))}
      </ul>
    </Section>
  );
}
