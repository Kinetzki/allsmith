import type { Circuit, Project } from "../../shared/contract";
import { type Details, DetailsPanel } from "../../shared/flat/DetailsPanel";
import { useFocusWhenOpened } from "../../shared/flat/useFocusWhenOpened";
import { useRoutedBoard } from "../../shared/state/routing";
import { ItemDetails } from "./details/ItemDetails";
import { SeveralComponents } from "./details/SeveralComponents";
import { componentsAmong } from "./model/components";
import { detailsOf } from "./model/details";
import { itemOf } from "./model/items";
import type { OpenPage } from "./model/open";
import { useOpenPage } from "./pages/openPage";

/** What is selected on the open page. */
export function CircuitPanel({ project, circuit }: { project: Project; circuit: Circuit }) {
  const page = useOpenPage(circuit);
  const panel = useFocusWhenOpened();
  const isLocked = useRoutedBoard({ type: "circuit", id: circuit.id }) !== undefined;
  const open: OpenPage | undefined = page && { project, circuit, page };

  const describe = (name: string): Details | undefined => {
    const item = open && itemOf(open, name);
    if (!open || !item) return undefined;
    return { ...detailsOf(project, open.page, item), form: <ItemDetails open={open} name={name} item={item} /> };
  };
  const common = (items: string[]) => {
    const several = componentsAmong(circuit, items);
    const key = several.map(({ id }) => id).join(" ");
    return open && several.length > 1 && <SeveralComponents key={key} open={open} components={several} />;
  };
  return (
    <div ref={panel}>
      <DetailsPanel describe={describe} common={common} isLocked={isLocked} />
    </div>
  );
}
