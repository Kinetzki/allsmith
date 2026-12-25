/** What something is called, and what it is. */
export type Fact = [name: string, value: string];

/** Measurements and properties to read. Every name appears once. */
export function Facts({ facts }: { facts: Fact[] }) {
  return (
    <dl className="ui-facts">
      {facts.map(([name, value]) => (
        <div key={name} style={{ display: "contents" }}>
          <dt>{name}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
