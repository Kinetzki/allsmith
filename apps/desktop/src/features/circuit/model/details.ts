import type { Page, Project } from "../../../shared/contract";
import type { Details } from "../../../shared/flat/DetailsPanel";
import { componentFacts, nameIn, statusFact } from "../../../shared/flat/facts";
import { distance2 } from "../../../shared/geometry/vector";
import { TITLES } from "../../../shared/model/captions";
import type { Fact } from "../../../shared/ui";
import { formatLengthWithUnit } from "../../../shared/units/length";
import type { PageItem } from "./items";

/** What an item on a page is, and what matters about it. */
export function detailsOf(project: Project, page: Page, item: PageItem): Details {
  const where: Fact = ["Page", page.name];
  switch (item.type) {
    case "unit": {
      const { component } = item;
      return {
        title: "Component",
        facts: [...componentFacts(project, component), ...statusFact(!component.fitted && "not fitted")],
      };
    }
    case "pin": {
      const { component, pin } = item;
      const use = component.pins[pin.number];
      const net: Fact[] = use?.type === "net" ? [["Net", use.net]] : [];
      return {
        title: "Pin",
        facts: [
          ["Number", pin.number],
          ["Name", pin.name || "None"],
          ...net,
          ["Component", component.reference],
          ...statusFact(use?.type === "unused" && "not connected on purpose"),
        ],
      };
    }
    case "caption": {
      const { caption, component } = item;
      return {
        title: TITLES[caption],
        facts: [["Text", component[caption] || "None"], ["Component", component.reference], where],
      };
    }
    case "supply": {
      const { net, symbol } = item.supply;
      return { title: "Supply", facts: [["Name", net], ["Symbol", nameIn(project.symbols, symbol)], where] };
    }
    case "wire": {
      const { from, to } = item.wire;
      return { title: "Wire", facts: [["Length", formatLengthWithUnit(distance2(from, to), project.units)], where] };
    }
    case "label":
      return { title: "Net name", facts: [["Name", item.label.net], where] };
    case "text":
      return { title: "Text", facts: [["Text", item.text.text || "None"], where] };
  }
}
