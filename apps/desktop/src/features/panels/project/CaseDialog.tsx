import { type ComponentProps, useState } from "react";

import type { Board, BoardId, CaseChoices, CasePlan, CaseSizes, Project } from "../../../shared/contract";
import { failedPath, fieldReason } from "../../../shared/ipc/failure";
import { standardPartName } from "../../../shared/model/screws";
import { makeCase } from "../../../shared/state/session";
import { openDocument } from "../../../shared/state/workspace";
import { Button, Checkbox, Dialog, ErrorNote, LengthInput, Select, Settling, useAction } from "../../../shared/ui";
import { namesInWords } from "../../../shared/units/count";
import { formatLength } from "../../../shared/units/length";
import { useCasePlan } from "./useCasePlan";

type SizeName = keyof CaseSizes;

const SIZES: [name: SizeName, label: string][] = [
  ["gap", "Gap around the board"],
  ["wall", "Walls"],
  ["below", "Room below the board"],
  ["floor", "Floor and lid"],
  ["above", "Room above the board"],
  ["corner", "Radius of the corners"],
  ["lip", "Lip of the lid"],
  ["play", "Play of the lid"],
  ["opening", "Gap in the openings"],
];
const TICKS = ["follows_outline", "screws", "openings"] as const;
const FIELDS: (string | undefined)[] = [...SIZES.map(([name]) => name), ...TICKS];

interface Wish extends Pick<CaseChoices, (typeof TICKS)[number]> {
  /** Those that the user has touched: `null` for an emptied field, and nothing for one that cannot be read. */
  sizes: Partial<Record<SizeName, number | null | undefined>>;
}

/** Everything as the app suggests it. */
const NOTHING_CHOSEN: Wish = { sizes: {} };

function choicesOf({ sizes, ...ticks }: Wish): CaseChoices {
  const typed = Object.entries(sizes).flatMap(([name, size]) => (typeof size === "number" ? [[name, size] as const] : []));
  const readable: Partial<CaseSizes> = Object.fromEntries(typed);
  return { ...ticks, ...readable };
}

interface CaseDialogProps {
  project: Project;
  /** The board that is chosen at first. */
  board: BoardId;
  onClose(): void;
}

/** Asks what the case for a board should be like, and opens it with the board in it. */
export function CaseDialog({ project, board: first, onClose }: CaseDialogProps) {
  const { boards, units } = project;
  const [board, setBoard] = useState(first);
  const [wish, setWish] = useState(NOTHING_CHOSEN);
  const { busy, failure, run, clear } = useAction();
  const choices = choicesOf(wish);
  const { plan, refusal } = useCasePlan(board, choices);
  const change = (next: Partial<Wish>) => {
    setWish((previous) => ({ ...previous, ...next }));
    clear();
  };
  const setSize = (name: SizeName, size: number | null | undefined) => {
    setWish((previous) => ({ ...previous, sizes: { ...previous.sizes, [name]: size } }));
    clear();
  };

  const problem = failure ?? refusal ?? null;
  const at = failedPath(problem)[0];
  const reasonAt = (field: (typeof FIELDS)[number]) => (problem && at === field ? fieldReason(problem) : undefined);
  const isReadable = Object.values(wish.sizes).every((size) => size !== undefined);
  const isLookedAt = plan !== undefined || refusal !== undefined;

  const make = () =>
    run(async () => {
      const { assembly } = await makeCase(board, choices);
      onClose();
      openDocument({ type: "assembly", id: assembly });
    });

  return (
    <Dialog
      title="Case for a board"
      width="medium"
      onCancel={onClose}
      actions={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button
            variant="primary"
            data-autofocus
            disabled={busy || !plan || refusal !== undefined || !isReadable}
            onClick={() => void make()}
          >
            Make the case
          </Button>
        </>
      }
    >
      <Select
        label="Board"
        value={board}
        options={boards.map(({ id, name }) => ({ value: id, label: name }))}
        onChange={(next) => {
          setBoard(next);
          setWish(NOTHING_CHOSEN);
          clear();
        }}
      />
      {!isLookedAt && <Settling>Looking at the board…</Settling>}
      {isLookedAt && (
        <>
          <Tick
            label="The walls follow the outline of the board"
            value={wish.follows_outline ?? plan?.follows_outline}
            reason={reasonAt("follows_outline")}
            onChange={(follows_outline) => change({ follows_outline })}
          />
          <Tick
            label="Screws go through the holes of the board"
            value={wish.screws ?? plan?.screws}
            reason={reasonAt("screws")}
            onChange={(screws) => change({ screws })}
          />
          <div className="pn-sizes" key={board}>
            {SIZES.map(([name, label]) => {
              const suggested = plan?.sizes[name];
              return (
                <LengthInput
                  key={name}
                  label={label}
                  units={units}
                  value={(name in wish.sizes ? wish.sizes[name] : suggested) ?? undefined}
                  placeholder={suggested === undefined ? "Automatic" : formatLength(suggested, units)}
                  error={reasonAt(name)}
                  onChange={(size) => setSize(name, size)}
                  onEmpty={() => setSize(name, null)}
                />
              );
            })}
          </div>
          <Openings
            offered={plan?.openings ?? []}
            wanted={wish.openings}
            captionOf={(component) => captionOf(project, boards.find(({ id }) => id === board), component)}
            reason={reasonAt("openings")}
            onChange={(openings) => change({ openings })}
          />
          {plan && <Remarks plan={plan} />}
        </>
      )}
      {problem && !FIELDS.includes(at) && <ErrorNote>{problem.message}</ErrorNote>}
    </Dialog>
  );
}

/** With what it is, because few people know a plug by its number alone. */
function captionOf({ circuits }: Project, board: Board | undefined, component: string): string {
  const circuit = circuits.find(({ id }) => id === board?.circuit);
  const value = circuit?.components.find(({ reference }) => reference === component)?.value;
  return value ? `${component} (${value})` : component;
}

const Tick = ({ reason, ...rest }: ComponentProps<typeof Checkbox> & { reason: string | undefined }) => (
  <div>
    <Checkbox {...rest} />
    {reason && <ErrorNote>{reason}</ErrorNote>}
  </div>
);

interface OpeningsProps {
  offered: CasePlan["openings"];
  /** Nothing as long as the user leaves it to the app. */
  wanted: string[] | undefined;
  captionOf(component: string): string;
  reason: string | undefined;
  onChange(components: string[]): void;
}

function Openings({ offered, wanted, captionOf, reason, onChange }: OpeningsProps) {
  const isOpen = ({ component, is_open }: OpeningsProps["offered"][number]) => wanted?.includes(component) ?? is_open;
  return (
    <fieldset className="pn-setting">
      <legend>Openings in the walls</legend>
      {offered.length === 0 && <p>Nothing on the board reaches its edge.</p>}
      {offered.map((one) => (
        <Checkbox
          key={one.component}
          label={captionOf(one.component)}
          value={isOpen(one)}
          onChange={(next) =>
            onChange(offered.filter((other) => (other === one ? next : isOpen(other))).map(({ component }) => component))
          }
        />
      ))}
      {reason && <ErrorNote>{reason}</ErrorNote>}
    </fieldset>
  );
}

function Remarks({ plan: { parts, not_done } }: { plan: CasePlan }) {
  const needed = parts.map((part) => `${part.count} × ${standardPartName(part)}`);
  return (
    <>
      {needed.length > 0 && <p>To screw it together you need {namesInWords(needed, needed.length)}.</p>}
      {not_done.map((remark) => (
        <p key={remark} className="pn-remark">
          {remark}
        </p>
      ))}
      <p className="pn-remark">The case does not follow later changes of the board.</p>
    </>
  );
}
