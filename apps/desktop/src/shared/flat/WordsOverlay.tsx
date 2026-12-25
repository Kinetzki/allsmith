import { type CSSProperties, useEffect, useReducer, useSyncExternalStore } from "react";

import type { Vec2 } from "../geometry/vector";
import type { FlatController } from "./FlatController";
import type { Words } from "./tool";

/** Of the height of the font, in the font of the window. */
const CAPITAL = 0.7;

/** Words that follow the pointer, about as large as they will be in the picture. */
export function WordsOverlay({ controller }: { controller: FlatController }) {
  const words = useSyncExternalStore(controller.onOverlay, () => controller.overlay.words);
  const [, move] = useReducer((count: number) => count + 1, 0);
  useEffect(() => controller.onCamera(move), [controller]);
  if (words.length === 0) return null;
  const perPixel = controller.perPixel();
  return words.map((each, index) => {
    const pixel = controller.pixelOf(each.at);
    return (
      pixel && (
        <p key={index} className="fl-words" style={styleOf(each, pixel, perPixel)}>
          {each.text}
        </p>
      )
    );
  });
}

function styleOf(words: Words, [left, top]: Vec2, perPixel: number): CSSProperties {
  const [red, green, blue] = words.color;
  const { across, down, turning } = words.side ? onBoard(words) : onPage(words);
  return {
    left,
    top,
    fontSize: words.size / CAPITAL / perPixel,
    color: `rgb(${red} ${green} ${blue})`,
    textAlign: words.side && "center",
    transformOrigin: `${across}% ${down}%`,
    transform: `translate(-${across}%, -${down}%) ${turning}`,
  };
}

/** Which place of the words lies at the pixel, in parts of their width and height, and how they are turned around it. */
interface Lie {
  across: number;
  down: number;
  turning: string;
}

const onPage = ({ turn, isAbove }: Words): Lie => ({
  across: turn >= 180 ? 100 : 0,
  down: isAbove ? 100 : 50,
  turning: `rotate(${turn % 180 === 0 ? 0 : -90}deg)`,
});

const onBoard = ({ turn, side }: Words): Lie => ({
  across: 50,
  down: 50,
  turning: `rotate(${-turn}deg)${side === "back" ? " scaleX(-1)" : ""}`,
});
