import type {
  AddedParts,
  CircuitSymbol,
  Command,
  Component,
  ImportedParts,
  LeftOut,
  LibraryItem,
  LibraryRef,
  OwnLibrary,
  PartKind,
  Project,
  ProjectPart,
  Query,
  ShapeInSight,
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

/** The shipped library of the sample has none for the others. */
function shapeInSight(part: LibraryItem): ShapeInSight {
  if (part.type !== "footprint" || part.footprint.pads.every(({ kind }) => kind === "hole")) return { type: "nothing" };
  return part.footprint.models.length > 0 ? { type: "own" } : { type: "missing", similar: 0 };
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
      case "library_shape":
        return shapeInSight(libraryItem("footprint", name, project));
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
  private add(part: ProjectPart, replace: boolean): AddedParts {
    const { project } = this.session;
    const item = partOf(project, part);
    const names = [this.write(item, replace)];
    const proposed = item.type === "symbol" ? item.symbol.footprint : null;
    const isMissing = !this.own.some((known) => known.type === "footprint" && sourceOf(known) === proposed);
    const footprint =
      proposed && isOwn(proposed) && isMissing && project.footprints.find(({ source }) => source === proposed);
    if (footprint) names.push(this.write({ type: "footprint", footprint }, false));
    return { names, ...modelOf(project, part) };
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

function partOf(project: Project, part: ProjectPart): LibraryItem {
  const { type } = part;
  if (type === "footprint") return { type, footprint: find(project.footprints, part.footprint) };
  if (type === "symbol") return { type, symbol: find(project.symbols, part.symbol) };
  return { type: "symbol", symbol: asPart(project, find(componentsOf(project), part.component)) };
}

const componentsOf = ({ circuits }: Project): Component[] => circuits.flatMap(({ components }) => components);

/** A component as a part of its own, called like its value if that is another one than its symbol has. */
function asPart({ symbols, footprints }: Project, component: Component): CircuitSymbol {
  const symbol = find(symbols, component.symbol);
  const footprint = footprints.find(({ id }) => id === component.footprint)?.source ?? symbol.footprint;
  const value = component.value.trim();
  return value && value !== symbol.value ? { ...symbol, name: value, value, footprint } : { ...symbol, footprint };
}

/** A symbol has the one that all its components have. One that was chosen for another value does not count (A457). */
function modelOf(project: Project, part: ProjectPart): Omit<AddedParts, "names"> {
  const isMeant = ({ id, symbol }: Component) =>
    part.type === "component" ? id === part.component : part.type === "symbol" && symbol === part.symbol;
  const all = componentsOf(project)
    .filter(isMeant)
    .flatMap(({ simulation }) => (simulation?.type === "model" ? [simulation] : []));
  const given = all.filter(({ for_value }) => !for_value);
  const [first] = given;
  const models_differ = given.some((other) => JSON.stringify(other) !== JSON.stringify(first));
  const model = first && !models_differ ? find(project.simulation_models, first.model).name : null;
  return { simulation_model: model, models_differ, model_of_old_value: !first && all.length > 0 };
}
