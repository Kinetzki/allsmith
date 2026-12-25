import type { LibraryItem, Project } from "../../../shared/contract";
import { usersOf } from "../../../shared/model/usage";
import { Section } from "../../../shared/ui";
import { namesInWords } from "../../../shared/units/count";
import type { OnFailure } from "./corrections";
import { FootprintDetails } from "./FootprintDetails";
import { SymbolDetails } from "./SymbolDetails";

interface ProjectPartPanelProps {
  project: Project;
  item: LibraryItem;
  onFailure: OnFailure;
}

/** The texts of a symbol or footprint, and what a correction reaches. */
export function ProjectPartPanel({ project, item, onFailure }: ProjectPartPanelProps) {
  const { type } = item;
  const { id, name } = item.type === "symbol" ? item.symbol : item.footprint;
  const { names, amount } = usersOf(project, { type, id });
  return (
    <Section title={`${type === "symbol" ? "Symbol" : "Footprint"} ${name}`}>
      <div className="fl-form">
        <p title={names.join(", ")}>
          {amount === 0
            ? "Nothing in the project uses it."
            : `Used by ${namesInWords(names)}. ${amount === 1 ? "It follows" : "All of them follow"} this correction.`}{" "}
          The library stays as it is.
        </p>
        {item.type === "symbol" ? (
          <SymbolDetails symbol={item.symbol} onFailure={onFailure} />
        ) : (
          <FootprintDetails footprint={item.footprint} units={project.units} onFailure={onFailure} />
        )}
      </div>
    </Section>
  );
}
