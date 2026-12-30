import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { ASSEMBLY, BRACKET, open, PIN, shape } from "../../../../test/support/assembly";
import { withBoardInAssembly } from "../../../../test/support/boardInAssembly";
import { reasons } from "../../../../test/support/details";
import { fill, pick, press, submit, tick } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import { id, IDS, rectangle } from "../../../dev/sample";
import type { Instance, Joint, Part, Project } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { undo } from "../../../shared/state/session";
import { workspace } from "../../../shared/state/workspace";

const [TALL, TALL_BODY, CAP, SECOND, SEAT, LID, THIRD_HOLE] = [900, 902, 903, 904, 905, 906, 907].map(id) as [
  string, string, string, string, string, string, string,
];
const IN_HOLE = "Pin block 1";

const tall: Part = {
  id: TALL,
  name: "Tall pin",
  features: [
    {
      id: id(901),
      name: "Sketch 1",
      kind: { type: "sketch", sketch: { plane: { type: "xy", offset: 0 }, entities: rectangle(910, 14, 14), constraints: [] } },
    },
    {
      id: TALL_BODY,
      name: "Extrude 1",
      kind: { type: "extrude", sketch: id(901), distance: 40, direction: "normal", operation: { type: "new_body" } },
    },
  ],
};

const more = (project: Project, instance: string, part: string, translation: [number, number, number]): void => {
  const placement: Instance["placement"] = { translation, rotation: [0, 0, 0, 1] };
  project.assemblies[0]?.instances.push({ id: instance, name: "", part, grounded: false, placement });
};

const joined = (joint: Pick<Joint, "id" | "name" | "parent" | "child">): Joint => ({
  ...joint,
  flip: true,
  motion: { type: "rigid" },
});

/** The pin stands on the plate and carries another one. */
function onPlate(project: Project): void {
  project.parts.push(structuredClone(tall));
  more(project, CAP, IDS.pin, [33, 18, 42]);
  project.assemblies[0]?.joints.push(
    joined({
      id: SEAT,
      name: "Seat",
      parent: { instance: BRACKET, at: shape("face", `${IDS.plate}/top`) },
      child: { instance: PIN, at: shape("face", `${IDS.pinBody}/bottom`) },
    }),
    joined({
      id: LID,
      name: "Lid",
      parent: { instance: PIN, at: shape("face", `${IDS.pinBody}/top`) },
      child: { instance: CAP, at: { type: "origin" } },
    }),
  );
}

/** The pin is joined to the first of the two holes in the plate. */
function inHole(project: Project): void {
  project.assemblies[0]?.joints.push(
    joined({
      id: SEAT,
      name: "Seat",
      parent: { instance: BRACKET, at: shape("edge", `${IDS.hole}/top/0`) },
      child: { instance: PIN, at: { type: "origin" } },
    }),
  );
}

/** The whole menu of a row, with what is missing before an entry can be chosen. */
function entriesOf(instance: string): string[] {
  press(`More for ${instance}`);
  const entries = screen.getAllByRole("menuitem").map(({ textContent }) => textContent);
  press(`More for ${instance}`);
  return entries;
}

function begin(entry: "Exchange for another part…" | "Repeat at other places…", instance = IN_HOLE): void {
  press(`More for ${instance}`);
  fireEvent.click(screen.getByRole("menuitem", { name: entry }));
}

/** Where the edge around the plate's second hole stands in its list. */
async function secondRim(): Promise<number> {
  const { topology } = await backend.query.topology({ part: IDS.bracket });
  return topology.bodies[0]?.edges.findIndex(({ reference }) => reference.name === `${IDS.hole}/top/1`) ?? -1;
}

const rowsOf = (list: string) => within(screen.getByRole("list", { name: list })).getAllByRole("listitem");
const labelled = (name: string) => screen.queryByLabelText(name);

describe("T-PANEL-72 exchanging a part", () => {
  it("T-PANEL-72 offers every part but the one that is there, and closes when all joints hold", async () => {
    const fake = await open((project) => {
      onPlate(project);
      project.assemblies[0]?.joints.pop();
    });
    begin("Exchange for another part…");
    const offered = [...screen.getByLabelText<HTMLSelectElement>("New part").options].map(({ text }) => text);
    expect(offered).toEqual(["Bracket plate", "Tall pin"]);
    fill("New part", "Tall pin");
    await submit("Exchange");
    const wish = { assembly: ASSEMBLY, instances: [PIN], part: TALL };
    expect(fake.calls.filter(({ command }) => command === "tool_exchange_part").map(({ args }) => args)).toEqual([wish]);
    expect(workspace.get().task).toEqual({ type: "none" });
    expect(fake.project.assemblies[0]?.joints[0]?.child.at).toEqual(shape("face", `${TALL_BODY}/bottom`));
  });

  it("T-PANEL-72 lists the joints that hold nothing now, and leads to each of them", async () => {
    await open(onPlate);
    begin("Exchange for another part…");
    fill("New part", "Tall pin");
    await submit("Exchange");
    const [lost, ...others] = rowsOf("Joints to repair");
    expect(others).toEqual([]);
    expect(lost?.textContent).toBe("LidThe new part has no such face there.");
    fireEvent.click(within(lost!).getByRole("button", { name: "Lid" }));
    expect(workspace.get().task).toEqual({ type: "edit_joint", joint: LID });
  });

  it("T-PANEL-72 takes a joint off the list that was deleted, and shows the form again after an undo", async () => {
    await open(onPlate);
    begin("Exchange for another part…");
    fill("New part", "Tall pin");
    await submit("Exchange");
    await undo();
    await settle();
    expect(screen.queryByRole("list", { name: "Joints to repair" })).toBeNull();
    fill("New part", "Tall pin");
    await submit("Exchange");
    await submit("Done");
    expect(workspace.get().task).toEqual({ type: "none" });
  });

  it("T-PANEL-72 exchanges all instances of the part on request", async () => {
    const fake = await open(onPlate);
    begin("Exchange for another part…");
    fill("New part", "Tall pin");
    tick("Also the other Pin block");
    await submit("Exchange");
    expect(fake.calls.find(({ command }) => command === "tool_exchange_part")?.args).toMatchObject({ instances: [PIN, CAP] });
    expect(fake.project.assemblies[0]?.instances.map((instance) => "part" in instance && instance.part)).toEqual([
      IDS.bracket, TALL, TALL,
    ]);
  });

  it("T-PANEL-72 shows why the app refuses, and ends when the instance is gone", async () => {
    const fake = await open(onPlate);
    begin("Exchange for another part…");
    fake.refuse("tool_exchange_part", { code: "NOT_FOUND", message: "the part does not exist" });
    await submit("Exchange");
    expect(reasons()).toEqual(["The part does not exist."]);
    await changeAs(fake, "agent", [{ type: "delete_instance", assembly: ASSEMBLY, instance: PIN }]);
    expect(workspace.get().task).toEqual({ type: "none" });
  });

  it("T-PANEL-72 says what is missing, and exchanges no boards", async () => {
    const fake = await open((project) => {
      withBoardInAssembly(project);
      project.parts = project.parts.filter((part) => part.id === IDS.pin);
    });
    expect(entriesOf(IN_HOLE)).toEqual(["Exchange for another part…needs another part", "Repeat at other places…needs a joint"]);
    expect(entriesOf("Blinker board")).toEqual(["Repeat at other places…needs a joint"]);
    await changeAs(fake, "agent", [{ type: "add_part", id: TALL, name: "Tall pin" }]);
    expect(entriesOf(IN_HOLE)[0]).toBe("Exchange for another part…");
    // One whose part was deleted can get another one.
    expect(entriesOf("Bracket plate 1")[0]).toBe("Exchange for another part…");
  });
});

describe("T-PANEL-72 repeating an instance", () => {
  const wishes = (fake: Awaited<ReturnType<typeof open>>) =>
    fake.calls.filter(({ command }) => command === "tool_repeat_instance").map(({ args }) => args.repetition);

  it("T-PANEL-72 puts one more at the other hole, with a joint of its own", async () => {
    const fake = await open(inHole);
    begin("Repeat at other places…");
    expect([labelled("Joint"), screen.queryByRole("checkbox", { name: /^Also/ })]).toEqual([null, null]);
    await submit("Repeat");
    expect(wishes(fake)).toEqual([{ instance: PIN, joint: SEAT, on_every_copy: false }]);
    expect(workspace.get().task).toEqual({ type: "none" });
    expect(rowsOf("Parts and boards in this assembly")).toHaveLength(3);
    expect(fake.project.assemblies[0]?.instances.at(-1)?.placement.translation).toEqual([73, 18, 12]);
    expect(fake.project.assemblies[0]?.joints.at(-1)?.parent.at).toEqual(shape("edge", `${IDS.hole}/top/1`));
  });

  it("T-PANEL-72 names what was at one of the places already", async () => {
    await open((project) => {
      inHole(project);
      const kind = project.parts[0]?.features[2]?.kind;
      if (kind?.type === "sketch") {
        kind.sketch.entities.push({ id: THIRD_HOLE, construction: false, geometry: { type: "point", at: [40, 40] } });
      }
      more(project, SECOND, IDS.pin, [73, 18, 12]);
      project.assemblies[0]!.instances.at(-1)!.name = "Spare";
    });
    begin("Repeat at other places…");
    await submit("Repeat");
    expect(screen.getByText("1 added. Spare was there already.")).toBeDefined();
    await submit("Done");
    expect(workspace.get().task).toEqual({ type: "none" });
    begin("Repeat at other places…");
    await submit("Repeat");
    expect(reasons()).toEqual(["There is one at every such place already."]);
  });

  it("T-PANEL-72 fills the other copies of what holds it on request", async () => {
    const fake = await open((project) => {
      inHole(project);
      more(project, SECOND, IDS.bracket, [0, 100, 0]);
    });
    begin("Repeat at other places…");
    tick("Also on the other Bracket plate");
    await submit("Repeat");
    expect(wishes(fake)).toEqual([{ instance: PIN, joint: SEAT, on_every_copy: true }]);
    const places = fake.project.assemblies[0]?.instances.slice(3).map(({ placement }) => placement.translation);
    expect(places).toEqual([[73, 18, 12], [33, 118, 12], [73, 118, 12]]);
  });

  it("T-PANEL-72 puts one more only at the places that are picked", async () => {
    const fake = await open(inHole);
    begin("Repeat at other places…");
    fill("Where", "Places that I pick");
    await submit("Repeat");
    expect(reasons()).toEqual(["Pick at least one edge."]);
    await pick(IDS.pin, "edge", 0, PIN);
    expect(reasons()).toEqual(["Pick places on Bracket plate 1."]);
    await pick(IDS.bracket, "face", 0, BRACKET);
    expect(labelled("Remove")).toBeNull();
    const place = await pick(IDS.bracket, "edge", await secondRim(), BRACKET);
    expect(reasons()).toEqual([]);
    await submit("Repeat");
    expect(wishes(fake)).toEqual([{ instance: PIN, joint: SEAT, places: [place], on_every_copy: false }]);
    expect(fake.project.assemblies[0]?.instances.at(-1)?.placement.translation).toEqual([73, 18, 12]);
    expect(workspace.get().task).toEqual({ type: "none" });
  });

  it("T-PANEL-72 takes the places that are selected already", async () => {
    const fake = await open(inHole);
    const place = await pick(IDS.bracket, "edge", await secondRim(), BRACKET);
    begin("Repeat at other places…");
    fill("Where", "Places that I pick");
    await submit("Repeat");
    expect(wishes(fake)).toEqual([{ instance: PIN, joint: SEAT, places: [place], on_every_copy: false }]);
  });

  it("T-PANEL-72 asks for the joint when several hold it", async () => {
    const fake = await open((project) => {
      inHole(project);
      more(project, SECOND, TALL, [0, 0, 60]);
      project.parts.push(structuredClone(tall));
      const [parent, child] = [SECOND, PIN].map((instance) => ({ instance, at: { type: "origin" } as const }));
      project.assemblies[0]?.joints.push(joined({ id: LID, name: "", parent: parent!, child: child! }));
    });
    begin("Repeat at other places…");
    const offered = [...screen.getByLabelText<HTMLSelectElement>("Joint").options].map(({ text }) => text);
    expect(offered).toEqual(["Seat, to Bracket plate 1", "Rigid, to Tall pin"]);
    fill("Where", "Places that I pick");
    await pick(IDS.bracket, "edge", await secondRim(), BRACKET);
    fill("Joint", "Rigid, to Tall pin");
    await submit("Repeat");
    expect(reasons()).toEqual(["Pick at least one face or edge."]);
    fill("Where", "All equal places");
    await submit("Repeat");
    expect(wishes(fake)).toEqual([{ instance: PIN, joint: LID, on_every_copy: false }]);
    expect(reasons()[0]).toMatch(/^No other place is like this one/);
  });
});
