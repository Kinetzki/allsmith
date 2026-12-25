import type {
  Command,
  ImportedParts,
  LeftOut,
  LibraryItem,
  LibraryRef,
  OwnLibrary,
  PartKind,
  Project,
  ProjectPart,
  Query,
  SkippedFile,
} from "../shared/contract";
import { isOwn } from "../shared/model/libraryNames";
import type { FakeBackend } from "./fakeBackend";
import { libraryItem, lookAlso, searchLibrary, sourceOf } from "./library";
import { partPicture, type Pose } from "./libraryPicture";
import { find } from "./lists";
import { refusal } from "./refusal";

type Args = Record<string, unknown>;

const USUAL_FOLDER = "C:\\Users\\Sample\\Documents\\allsmith\\library";

interface PartFile {
  parts: LibraryItem[];
  left_out: LeftOut[];
}

/** The library of parts, with one that belongs to the user, and what a project has of its own. */
export class FakeLibrary {
  /** What is in the user's own library. */
  readonly own: LibraryItem[] = [];
  /** Files of the own library that are of no use. */
  skipped: SkippedFile[] = [];
  /** What the user picks in the dialog for files of KiCad. Nothing when they cancel it. */
  file: PartFile | null = null;

  constructor(private readonly session: FakeBackend) {
    lookAlso(this.own);
  }

  answer(command: string, args: Args): unknown {
    const { project } = this.session;
    const { kind, name, unit } = args as { kind: PartKind; name: string; unit: number };
    switch (command) {
      case "library_search":
        return searchLibrary(args.query as Query, project);
      case "library_item":
        return libraryItem(kind, name, project);
      case "library_scene":
        return partPicture(libraryItem(kind, name, project), unit, args as unknown as Pose);
      case "library_part_scene":
        return partPicture(partOf(project, args.part as ProjectPart), unit);
      case "library_add":
        return this.add(args.part as ProjectPart, args.replace as boolean);
      case "library_own":
        return this.state();
      default:
        throw new Error(`The app has no command ${command}.`);
    }
  }

  /** Adds what the user picks to the project, all in one step. */
  importFile(): ImportedParts | null {
    if (!this.file) return null;
    const { parts, left_out } = structuredClone(this.file);
    const { project } = this.session;
    const taken = [...project.symbols, ...project.footprints].map(({ source }) => source);
    const known = parts.map(sourceOf).find((name) => taken.includes(name));
    if (known) {
      throw refusal("INVALID_ARGS", `the project has a part ${known} already. Correct that one, or choose another name`);
    }
    const commands = parts.map((part): Command =>
      part.type === "symbol" ? { type: "add_symbol", symbol: part.symbol } : { type: "add_footprint", footprint: part.footprint },
    );
    const namesOf = (type: PartKind) => parts.filter((part) => part.type === type).map(sourceOf);
    const outcome = this.session.change("user", commands, "Import symbols");
    return { outcome, symbols: namesOf("symbol"), footprints: namesOf("footprint"), left_out };
  }

  private state(): OwnLibrary {
    const folder = this.session.settings.folders.library ?? USUAL_FOLDER;
    return { folder, exists: this.own.length + this.skipped.length > 0, skipped: this.skipped };
  }

  /** A symbol takes its footprint along when that is an own part that the library lacks. */
  private add(part: ProjectPart, replace: boolean): LibraryRef[] {
    const item = partOf(this.session.project, part);
    const added = [this.write(item, replace)];
    const proposed = item.type === "symbol" ? item.symbol.footprint : null;
    if (!proposed || !isOwn(proposed) || this.own.some((known) => known.type === "footprint" && sourceOf(known) === proposed)) {
      return added;
    }
    const footprint = this.session.project.footprints.find(({ source }) => source === proposed);
    return footprint ? [...added, this.write({ type: "footprint", footprint }, false)] : added;
  }

  private write(item: LibraryItem, replace: boolean): LibraryRef {
    const copy = structuredClone(item);
    const part = copy.type === "symbol" ? copy.symbol : copy.footprint;
    const id = `Own:${part.name}`;
    part.source = id;
    const place = this.own.findIndex((known) => known.type === copy.type && sourceOf(known) === id);
    if (place >= 0 && !replace) throw refusal("FILE_EXISTS", `the library has a part ${id} already`, { id });
    this.own.splice(place < 0 ? this.own.length : place, place < 0 ? 0 : 1, copy);
    return id;
  }
}

const partOf = ({ symbols, footprints }: Project, part: ProjectPart): LibraryItem =>
  part.type === "symbol"
    ? { type: "symbol", symbol: find(symbols, part.symbol) }
    : { type: "footprint", footprint: find(footprints, part.footprint) };
