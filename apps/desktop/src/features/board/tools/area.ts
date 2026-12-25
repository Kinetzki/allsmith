import type { Answer, FlatTool } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";
import { warnOfCrossing } from "../model/crossing";
import { colorOf } from "../model/looks";
import type { OpenBoard } from "../model/open";
import { copperLayer } from "./copper";
import { type Corners, cornersTool, noCorners } from "./corners";

/** Whether an area is filled with copper, or keeps some things out. */
export type AreaUse = "copper" | "keepout";

export interface DrawingArea extends Corners {
  use: AreaUse;
  /** As typed by the user, or empty. */
  net: string;
  /** The net of what the first corner was set on, when none was typed. */
  found: FoundNet | undefined;
}

export interface FoundNet {
  answer: Promise<string | null>;
  /** Missing until the app has answered. */
  name?: string | null;
}

export const newAreaTool = (): DrawingArea => ({ ...noCorners(), use: "copper", net: "", found: undefined });

export interface AreaActions {
  /** Asks for the net of what lies there. Nothing when it can have none. */
  findNet(item: string | undefined): FoundNet | undefined;
  close(corners: Vec2[]): Answer;
}

/** Sets the corners of an area on the copper layer on top. */
export function areaTool(
  state: DrawingArea,
  open: OpenBoard,
  become: (next: DrawingArea) => void,
  { findNet, close }: AreaActions,
): FlatTool {
  const { layer, hint } = copperLayer(open);
  const isNetWanted = state.use === "copper" && state.net === "";
  const drawing = (found: FoundNet | undefined) =>
    cornersTool(state, ({ corners }) => become({ ...state, corners, found: corners.length > 0 ? found : undefined }), {
      grid: open.grid,
      color: colorOf(layer),
      hint: `Click the corners of the area, one after the other.${isNetWanted ? NET_HINT : ""}${hint}`,
      warn: state.use === "copper" ? warnOfCrossing : undefined,
      close,
    });
  const tool = drawing(state.found);
  const isFirst = isNetWanted && state.corners.length === 0;
  return {
    ...tool,
    press: (pointer, isSecond) =>
      (isFirst && !isSecond ? drawing(findNet(pointer.item)) : tool).press?.(pointer, isSecond),
  };
}

const NET_HINT = " It gets the net of what the first one lies on.";
