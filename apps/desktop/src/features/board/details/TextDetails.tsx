import type { BoardText, Horizontal, LayerText, TextPlace, TextStyle, Vertical } from "../../../shared/contract";
import { LONGEST_TEXT } from "../../../shared/model/limits";
import { AngleProperty, LengthProperty, type Option, SelectProperty, TextProperty } from "../../../shared/ui";
import { correct } from "../corrections";
import { draw } from "../model/edits";
import type { OpenBoard } from "../model/open";
import { LayerProperty } from "./LayerProperty";

const ACROSS: Option<Horizontal>[] = [
  { value: "left", label: "Left" },
  { value: "center", label: "Centre" },
  { value: "right", label: "Right" },
];

const ALONG: Option<Vertical>[] = [
  { value: "top", label: "Top" },
  { value: "center", label: "Middle" },
  { value: "bottom", label: "Bottom" },
];

export function TextDetails({ open, text: drawn }: { open: OpenBoard; text: BoardText }) {
  const { units } = open.project;
  const { text } = drawn;
  const { place } = text;
  const { style } = place;
  const set = (changed: Partial<LayerText>, label = "Change text") =>
    correct(open.board.id, [draw({ texts: [{ ...drawn, text: { ...text, ...changed } }] })], label);
  const setPlace = (changed: Partial<TextPlace>, label?: string) => set({ place: { ...place, ...changed } }, label);
  const setStyle = (changed: Partial<TextStyle>) => setPlace({ style: { ...style, ...changed } });
  const [width, height] = style.size;
  return (
    <div className="fl-form">
      <TextProperty
        label="Text"
        value={text.text}
        hint="Shift+Enter begins a new line."
        maxLength={LONGEST_TEXT}
        hasLines
        // An empty one would stay on the board without anybody seeing it.
        send={async (words) => (words ? set({ text: words }) : "Enter a text, or delete it.")}
      />
      <LayerProperty open={open} value={text.layer} send={(layer) => set({ layer })} />
      <LengthProperty
        label="Size"
        units={units}
        value={height}
        send={(next) => setStyle({ size: [(width * next) / height, next] })}
      />
      <LengthProperty label="Pen" units={units} value={style.pen} send={(pen) => setStyle({ pen })} />
      <AngleProperty label="Angle" value={place.angle} send={(angle) => setPlace({ angle }, "Turn")} />
      <SelectProperty
        label="Across"
        value={style.horizontal}
        options={ACROSS}
        send={(horizontal) => setStyle({ horizontal })}
      />
      <SelectProperty
        label="Upright"
        value={style.vertical}
        options={ALONG}
        send={(vertical) => setStyle({ vertical })}
      />
    </div>
  );
}
