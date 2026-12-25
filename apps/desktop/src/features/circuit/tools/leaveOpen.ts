import { crossAt } from "../../../shared/flat/marks";
import type { FlatTool } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";
import { endAt } from "../model/connections";
import { itemOf, type PageItem } from "../model/items";
import { CROSS_REACH, PEN, UNUSED_PIN } from "../model/looks";
import type { ToolContext } from "./context";

type PinItem = Extract<PageItem, { type: "pin" }>;

const isMarked = ({ component, pin }: PinItem): boolean => component.pins[pin.number]?.type === "unused";
const crossOn = (at: Vec2) => crossAt(at, CROSS_REACH, PEN, UNUSED_PIN);

/** Marks pins that stay open on purpose, so that the check does not ask for a connection there. */
export function leaveOpenTool({ open, send }: Omit<ToolContext<never>, "become">): FlatTool {
  const pinAt = (name: string | undefined) => {
    const item = name === undefined ? undefined : itemOf(open, name);
    return item?.type === "pin" ? item : undefined;
  };
  return {
    hint: "Click a pin that stays open on purpose. Another click takes the mark away.",
    look: (pointer) => {
      const end = pointer && endAt(open, pointer);
      const pin = pinAt(end?.item);
      if (!end || !pin) return {};
      return { hovered: end.item, strokes: isMarked(pin) ? [] : crossOn(end.at) };
    },
    press: (pointer, isSecond) => {
      const pin = pinAt(endAt(open, pointer).item);
      if (!pin || isSecond) return;
      const pins = [`${pin.component.id}.${pin.pin.number}`];
      return isMarked(pin)
        ? send([{ type: "disconnect", pins }], "Take mark from pin")
        : send([{ type: "leave_open", pins }], "Leave pin open");
    },
  };
}
