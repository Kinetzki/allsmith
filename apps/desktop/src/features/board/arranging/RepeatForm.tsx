import { useState } from "react";

import type { BoardTool as Wish, Channel, Channels, Remark } from "../../../shared/contract";
import { compareNames } from "../../../shared/flat/listing";
import { backend } from "../../../shared/ipc/backend";
import { sentence } from "../../../shared/ipc/failure";
import { commonTo } from "../../../shared/model/commonTo";
import { showItems } from "../../../shared/state/itemSelection";
import { useSession } from "../../../shared/state/session";
import { useReply } from "../../../shared/state/useReply";
import { Button, Checkbox, ErrorNote, Select } from "../../../shared/ui";
import { namesInWords } from "../../../shared/units/count";
import { itemOf } from "../model/items";
import type { OpenBoard } from "../model/open";
import { type FormProps, WishForm } from "../work/WishForm";
import { chosenComponents } from "./chosen";

/** So many components of a group are named. */
const NAMED = 4;

interface Group {
  channel: Channel;
  /** What stands for the main component. It names the group, whatever stays. */
  id: string;
  /** What stands for the component that the others are laid out around. */
  stays: string;
}

/** Lays groups that are wired like the selected components out in the same way (D158, D159). */
export function RepeatForm({ open, selected }: FormProps) {
  const components = chosenComponents(open, selected);
  const { found, failure, isLatest } = useEqualGroups(open, components);
  const [preferred, setPreferred] = useState<string>();
  const [left, setLeft] = useState<string[]>([]);

  const standing = components.filter((item) => hasPlace(open, item));
  const center = [preferred, found?.main, ...standing].find((item) => item !== undefined && standing.includes(item));
  const options = standing
    .map((value) => ({ value, label: referenceOf(open, value) }))
    .toSorted((a, b) => compareNames(a.label, b.label));
  const groups = found && center !== undefined ? groupsAround(found, center) : [];
  const offered = groups.filter(({ stays }) => hasPlace(open, stays));
  const isTicked = ({ id }: Group) => !left.includes(id);
  const ticked = offered.filter(isTicked);
  const tick = (of: Group[], next: boolean) => {
    const ids = of.map(({ id }) => id);
    setLeft([...left.filter((id) => !ids.includes(id)), ...(next ? [] : ids)]);
  };
  const wish: Wish | undefined =
    isLatest && ticked.length > 0 ? { type: "repeat_channel", components, to: ticked.map(({ stays }) => stays) } : undefined;

  const about = () => {
    if (components.length === 0) return "Select the components of a finished group.";
    if (!found) return "";
    if (center === undefined) return "Give the selected components their places first.";
    if (groups.length === 0) return "No other group is wired like the selected components.";
    if (offered.length === 0) return "Place one component of each group first. The others follow it.";
    return ticked.length === 0 ? "Tick a group." : "What would break a rule is left out.";
  };

  return (
    <WishForm open={open} title="Repeat layout for equal groups" wish={wish} action="Repeat" about={about()}>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
      {center !== undefined && groups.length > 0 && (
        <>
          <Select
            label="Stays in place"
            value={center}
            options={options}
            onChange={setPreferred}
            hint="So does what stands for it in each group."
          />
          <div className="bd-remarks" role="group" aria-label="Equal groups">
            <h3>Equal groups</h3>
            <ul>
              {groups.length > 1 && (
                <li>
                  <Checkbox
                    label={`All ${groups.length} groups`}
                    value={ticked.length > 0 && commonTo(offered.map(isTicked))}
                    disabled={offered.length === 0}
                    onChange={(next) => tick(offered, next)}
                  />
                </li>
              )}
              {groups.map((group) => (
                <GroupLine
                  key={group.id}
                  open={open}
                  group={group}
                  isTicked={ticked.includes(group)}
                  onTick={(next) => tick([group], next)}
                />
              ))}
            </ul>
          </div>
        </>
      )}
      {found && found.not_chosen.length > 0 && <NotSelected selected={selected} remarks={found.not_chosen} />}
      {found && found.unlike.length > 0 && (
        <div className="bd-remarks" role="group" aria-label="Not alike">
          <h3>Not alike</h3>
          <ul>
            {found.unlike.map(({ what, reason }) => (
              <li key={what}>
                <p>{sentence(`${what} ${reason}`)}</p>
              </li>
            ))}
          </ul>
        </div>
      )}
    </WishForm>
  );
}

interface GroupLineProps {
  open: OpenBoard;
  group: Group;
  isTicked: boolean;
  onTick(next: boolean): void;
}

function GroupLine({ open, group: { channel, stays }, isTicked, onTick }: GroupLineProps) {
  const others = channel.pairs.map(([, other]) => other).filter((other) => other !== stays);
  const names = [stays, ...others].map((item) => referenceOf(open, item));
  const canFollow = hasPlace(open, stays);
  const remarks = channel.differences.map(({ what, reason }) => sentence(`${what} ${reason}`));
  return (
    <li>
      <Checkbox label={namesInWords(names, NAMED)} value={isTicked} disabled={!canFollow} onChange={onTick} />
      {(canFollow ? remarks : [`${names[0]} has no place yet.`, ...remarks]).map((words) => (
        <p key={words} className="bd-remark">
          {words}
        </p>
      ))}
    </li>
  );
}

/** Whoever finishes a group seldom means to repeat only a part of it. */
function NotSelected({ selected, remarks }: { selected: string[]; remarks: Remark[] }) {
  const [have, are] = remarks.length === 1 ? ["has", "is"] : ["have", "are"];
  const names = namesInWords(remarks.map(({ what }) => what));
  return (
    <div className="bd-choices">
      <p className="bd-remark">{`${names} ${have} a like in every group, but ${are} not selected.`}</p>
      <Button onClick={() => showItems([...selected, ...remarks.flatMap(({ items }) => items)], null)}>Select as well</Button>
    </div>
  );
}

/** Asks again after every change, and shows what was found before until the answer is there. */
function useEqualGroups({ board }: OpenBoard, components: string[]) {
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  const question = components.length > 0 ? [revision, board.id, ...components].join(" ") : undefined;
  const reply = useReply(question, () => backend.query.channels(board.id, components));
  const { value: found, failure } = (question !== undefined && reply) || {};
  return { found, failure, isLatest: reply?.question === question };
}

const groupsAround = ({ main, groups }: Channels, center: string): Group[] =>
  groups.flatMap((channel) => {
    const [id, stays] = [main, center].map((item) => channel.pairs.find(([own]) => own === item)?.[1]);
    return id === undefined || stays === undefined ? [] : [{ channel, id, stays }];
  });

function hasPlace({ project, board }: OpenBoard, name: string): boolean {
  const item = itemOf(project, board, name);
  return item?.type === "component" && item.placement !== undefined;
}

function referenceOf({ project, board }: OpenBoard, name: string): string {
  const item = itemOf(project, board, name);
  return item?.type === "component" ? item.component.reference : name;
}
