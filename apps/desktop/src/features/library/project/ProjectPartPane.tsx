import type { LibraryItem, Project } from "../../../shared/contract";
import type { OnFailure } from "./corrections";
import { FootprintPane } from "./FootprintPane";
import { SymbolPane } from "./SymbolPane";

interface ProjectPartPaneProps {
  project: Project;
  item: LibraryItem;
  onFailure: OnFailure;
}

/** A symbol or footprint of the project: what it looks like, and its pins or pads to correct (D46). */
export const ProjectPartPane = ({ project, item, onFailure }: ProjectPartPaneProps) =>
  item.type === "symbol" ? (
    <SymbolPane symbol={item.symbol} onFailure={onFailure} />
  ) : (
    <FootprintPane footprint={item.footprint} units={project.units} onFailure={onFailure} />
  );
