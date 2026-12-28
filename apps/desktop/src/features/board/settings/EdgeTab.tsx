import { useState } from "react";

import type { BoardOutline, DisplayUnits } from "../../../shared/contract";
import { type Box, boxCorners } from "../../../shared/flat/box";
import { difference } from "../../../shared/flat/grid";
import { rectangularEdge, whyNoRadius, whyNoSide } from "../../../shared/model/boardEdge";
import { Button, ErrorNote, type Fact, Facts, LengthInput } from "../../../shared/ui";
import { countsInWords } from "../../../shared/units/count";
import { formatLength, formatLengthWithUnit } from "../../../shared/units/length";
import { correct } from "../corrections";
import { drawEdge } from "../editor";
import { presentOutline } from "../followed";
import { turnBoard } from "../look/look";
import { edgeOf, withCutouts } from "../model/edge";
import type { OpenBoard } from "../model/open";
import { followed, FollowedSketch, SketchEdge } from "./SketchEdge";

type Size = Record<"width" | "height" | "radius", number | undefined>;

/** Where the board ends: as a rectangle, as drawn with clicks, where a sketch of a part does, or nowhere yet. */
export function EdgeTab({ project, board }: OpenBoard) {
  const { units } = project;
  const { outline } = board;
  const [typed, setTyped] = useState<Partial<Size>>({});
  const [refusal, setRefusal] = useState<string>();
  const present = presentOutline(board);
  const edge = edgeOf(present);
  const { width, height, radius }: Size = { ...sizeOf(edge?.extent), radius: 0, ...typed };
  const errors = { width: whyNoSide(width), height: whyNoSide(height), radius: whyNoRadius(radius, width, height) };
  const isReady = width && height && radius !== undefined && !errors.width && !errors.height && !errors.radius;
  const next = isReady ? rectangle(width, height, radius, present) : undefined;
  const input = (label: string, name: keyof Size, value: number | undefined) => (
    <LengthInput
      label={label}
      units={units}
      value={value}
      error={errors[name]}
      onChange={(changed) => setTyped((before) => ({ ...before, [name]: changed }))}
    />
  );
  const send = (next: BoardOutline, label: string) => correct(board.id, [{ type: "set_outline", outline: next }], label);
  const set = async (next: BoardOutline, label: string) => setRefusal(await send(next, label));
  const size = edge ? described(edge.extent, edge.cutouts.length, units) : "None yet";
  const facts: Fact[] = outline.type === "sketch" ? [["Edge now", followed(project, outline)]] : [["Edge now", size]];
  if (outline.type === "sketch" && edge) facts.push(["Size", size]);

  return (
    <div className="bd-settings">
      <Facts facts={facts} />
      {outline.type === "sketch" && (
        <FollowedSketch
          project={project}
          outline={outline}
          onKeep={edge && (() => void set(present, "Keep the edge without the sketch"))}
        />
      )}
      <fieldset>
        <legend>Rectangle</legend>
        <p>Its lower left corner lies at the origin.</p>
        {input("Width", "width", width)}
        {input("Height", "height", height)}
        {input("Corner radius", "radius", radius)}
        {next && <CutoutNote kept={next.kept} lost={next.lost} />}
        <Button disabled={!next} onClick={() => next && void set(next.outline, "Set the edge")}>
          Set the edge
        </Button>
      </fieldset>
      <fieldset>
        <legend>Any other shape</legend>
        <p>Click its corners on the board, one after the other.</p>
        <Button
          icon="line"
          onClick={() => {
            turnBoard(board.id, "2d");
            drawEdge();
          }}
        >
          Draw the edge
        </Button>
      </fieldset>
      <SketchEdge project={project} outline={outline} onFollow={(next) => send(next, "Follow a sketch")} />
      {(edge || outline.type === "sketch") && (
        <div>
          <Button icon="delete" onClick={() => void set({ type: "none" }, "Remove the edge")}>
            Remove the edge
          </Button>
        </div>
      )}
      {refusal && <ErrorNote>{refusal}</ErrorNote>}
    </div>
  );
}

function CutoutNote({ kept, lost }: { kept: number; lost: number }) {
  if (kept + lost === 0) return null;
  const stays = kept > 0 ? `${countsInWords([[kept, "cut-out"]])} ${kept > 1 ? "stay" : "stays"}.` : "";
  const goes = lost > 0 ? `${countsInWords([[lost, "cut-out"]])} would lie outside and ${lost > 1 ? "go" : "goes"}.` : "";
  return <p>{[stays, goes].filter(Boolean).join(" ")}</p>;
}

function sizeOf(extent: Box | undefined): Pick<Size, "width" | "height"> {
  if (!extent) return { width: undefined, height: undefined };
  const [width, height] = difference(extent.max, extent.min);
  return { width, height };
}

function described(extent: Box, cutouts: number, units: DisplayUnits): string {
  const { width = 0, height = 0 } = sizeOf(extent);
  const size = `${formatLength(width, units)} \u00d7 ${formatLengthWithUnit(height, units)}`;
  return cutouts > 0 ? `${size}, ${countsInWords([[cutouts, "cut-out"]])}` : size;
}

const rectangle = (width: number, height: number, radius: number, before: Parameters<typeof withCutouts>[2]) =>
  withCutouts(rectangularEdge(width, height, radius), boxCorners({ min: [0, 0], max: [width, height] }), before);
