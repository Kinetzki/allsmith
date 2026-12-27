/**
 * What a file says next to a simulation model. Some draw lines from the name of a pin down to its number, which only
 * letters of equal width keep.
 */
export const ModelNotes = ({ notes }: { notes: string[] }) =>
  notes.length > 0 && <pre className="ci-notes">{notes.join("\n")}</pre>;
