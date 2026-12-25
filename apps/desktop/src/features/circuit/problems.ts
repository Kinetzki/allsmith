import type { Circuit, Page, Problem, Project } from "../../shared/contract";
import { clearItems, showItems } from "../../shared/state/itemSelection";
import { itemOf } from "./model/items";
import { openPage } from "./pages/openPage";

/** So much is seen around a problem, in millimetres. */
const REACH = 15;

const pageOf = ({ pages }: Circuit, problem: Problem): Page | undefined => pages.find(({ id }) => id === problem.page);

/** Where a problem is, in the words of the tabs of the pages. */
export const placeOfProblem = (circuit: Circuit, problem: Problem): string =>
  pageOf(circuit, problem)?.name ?? "On no page";

/** Opens the page with the problem, selects what breaks the rule there, and comes close to it. */
export function showProblem(project: Project, circuit: Circuit, problem: Problem): void {
  const page = pageOf(circuit, problem);
  if (!page) return clearItems();
  openPage(circuit.id, page.id);
  const items = problem.items.filter((item) => itemOf({ project, circuit, page }, item) !== undefined);
  showItems(items, { at: problem.at, radius: REACH, isClose: true });
}
