/** A component as it stands in a list, or a footprint that belongs to none. */
export interface ListedComponent {
  id: string;
  reference: string;
  value: string;
  /** Why it cannot be shown. */
  obstacle?: string | undefined;
  /** Whether it still needs a place. */
  isWaiting?: boolean;
  /** Why it cannot get one. */
  lack?: string | undefined;
}

/** As people count, so that R2 comes before R10. */
export const compareNames = new Intl.Collator("en", { numeric: true }).compare;

export const inOrder = (components: ListedComponent[]): ListedComponent[] =>
  components.toSorted((a, b) => compareNames(a.reference, b.reference));

/** Those whose reference or value contains the text, whether written large or small. */
export function matching(components: ListedComponent[], text: string): ListedComponent[] {
  const wanted = text.trim().toLowerCase();
  return components.filter((component) =>
    [component.reference, component.value].some((words) => words.toLowerCase().includes(wanted)),
  );
}
