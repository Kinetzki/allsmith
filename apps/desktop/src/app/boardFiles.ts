import type { BoardId, Exported, ExportItem } from "../shared/contract";
import { backend } from "../shared/ipc/backend";
import { toFailure } from "../shared/ipc/failure";
import { formatCopper } from "../shared/model/copper";
import { fileName } from "../shared/model/fileName";
import { session } from "../shared/state/session";
import { namesInWords } from "../shared/units/count";
import { copperInWords, sidesOf } from "./copperToOrder";
import { exportFolder, informExported } from "./exchange";
import { ask, attempt, type BoardFormat, type FilesOfBoard, inform, type RefusedBoard } from "./shell";

const NOT_SAVED = {
  fabrication: "The factory files are not saved yet",
  jlcpcb: "The files for JLCPCB are not saved yet",
} as const;

/** Makes the files that a manufacturer needs. When the board has errors, the user decides. */
export const exportFactoryFiles = (board: BoardId, despiteProblems = false): Promise<void> =>
  attempt(() =>
    askAboutErrors(board, () => exportFactoryFiles(board, true), async () => {
      const exported = await backend.exchange.exportTo({ type: "board", id: board }, "fabrication", despiteProblems);
      if (exported) informToOrder(exported);
    }),
  );

/** The same for JLCPCB, which solders the parts as well. The user chooses first which ones (D125). */
export const exportForJlcpcb = (board: BoardId, despiteProblems = false): Promise<void> =>
  attempt(() =>
    askAboutErrors(board, () => exportForJlcpcb(board, true), async () => {
      const kinds = await backend.query.jlcpcbKinds(board, despiteProblems);
      const goOn = () => writeForJlcpcb(board, despiteProblems);
      if (kinds.length === 0) return goOn();
      ask({ type: "parts_for_jlcpcb", board, kinds, goOn });
    }),
  );

const writeForJlcpcb = (board: BoardId, despiteProblems: boolean): Promise<void> =>
  attempt(() =>
    askAboutErrors(board, () => writeForJlcpcb(board, true), async () => {
      const exported = await exportFolder(
        NOT_SAVED.jlcpcb,
        () => writeForJlcpcb(board, despiteProblems),
        () => backend.exchange.exportTo({ type: "board", id: board }, "jlcpcb", despiteProblems),
      );
      if (exported) tellAbout("jlcpcb", exported.path, [exported]);
    }),
  );

/** Asks for a folder, and writes the files of all these boards into it (D127). */
export const exportBoards = (boards: BoardId[], format: BoardFormat, despiteProblems = false): Promise<void> =>
  attempt(() =>
    askAboutErrors(null, () => exportBoards(boards, format, true), async () => {
      const written = await exportFolder(
        NOT_SAVED[format],
        () => exportBoards(boards, format, despiteProblems),
        () => backend.exchange.exportAll(boards.map((id): ExportItem => ({ type: "board", id })), format, despiteProblems),
      );
      if (written) tellAbout(format, written.folder, written.exported);
    }),
  );

const nameOf = (id: BoardId): string =>
  session.get().snapshot?.project.boards.find((board) => board.id === id)?.name ?? "";

/** A single board is told about as if it had been exported alone. */
function tellAbout(format: BoardFormat, folder: string, boards: Exported[]): void {
  const [only] = boards.length === 1 ? boards : [];
  if (format === "jlcpcb") return ask({ type: "files_for_jlcpcb", path: only?.path ?? folder, boards });
  if (only) return informToOrder(only);
  inform(`Exported ${boards.length} boards to ${folder}. Order ${whatToOrder(boards)}.`);
}

/** The factory files name the thickness of the copper, but it is chosen with the order (D123). */
function informToOrder({ path, copper }: Exported): void {
  const toOrder = copperToOrder(copper);
  if (toOrder === null) return informExported(path);
  inform(`Exported to ${path}. Order the board with ${toOrder}.`);
}

const copperToOrder = (copper: Exported["copper"]): string | null =>
  copper && copperInWords(sidesOf(copper), ({ thickness }) => formatCopper(thickness));

/** Such as `Main.zip and ESC.zip with 35 µm (1 oz) copper, Power.zip with 70 µm (2 oz) copper`. */
function whatToOrder(boards: FilesOfBoard[]): string {
  const byCopper = new Map<string, string[]>();
  for (const { path, copper } of boards) {
    const toOrder = copperToOrder(copper) ?? "";
    byCopper.set(toOrder, [...(byCopper.get(toOrder) ?? []), fileName(path)]);
  }
  const isSame = byCopper.size === 1;
  return [...byCopper].map(([copper, names]) => `${isSame ? "them" : namesInWords(names, Infinity)} with ${copper}`).join(", ");
}

/** `only` is the board that is exported alone. Several boards are asked about at once (A592). */
async function askAboutErrors(
  only: BoardId | null,
  exportAnyway: () => Promise<void>,
  work: () => Promise<void>,
): Promise<void> {
  try {
    await work();
  } catch (cause) {
    const { code, details } = toFailure(cause);
    const refused = code === "BOARD_HAS_PROBLEMS" ? refusedBoards(only, details) : [];
    if (refused.length === 0) throw cause;
    ask({ type: "board_problems", refused, exportAnyway });
  }
}

function refusedBoards(only: BoardId | null, details: unknown): RefusedBoard[] {
  if (only !== null) return areErrors(details) ? [{ ...details, board: only, name: "This board" }] : [];
  if (typeof details !== "object" || details === null || !("boards" in details) || !Array.isArray(details.boards)) return [];
  return details.boards.filter(areErrorsOfBoard).map(({ target: { id }, total, problems }) => {
    return { board: id, name: nameOf(id), total, problems };
  });
}

/** What the app says about a refused board: how many errors it has, and the first of them. */
type Errors = Pick<RefusedBoard, "total" | "problems">;

const areErrors = (details: unknown): details is Errors =>
  typeof details === "object" &&
  details !== null &&
  "total" in details &&
  "problems" in details &&
  Array.isArray(details.problems);

const areErrorsOfBoard = (details: unknown): details is Errors & { target: { id: BoardId } } =>
  areErrors(details) && "target" in details;
