import { lineKey, valueAt } from "./lines";
import type { Axis, Scale } from "./range";
import { colorOf, sharp } from "./StripDrawing";
import type { Strip } from "./strips";

interface CrosshairProps {
  place: number;
  axis: Axis;
  x: Scale;
  strips: Strip[];
  /** The run whose lines stand out. */
  chosen: number | undefined;
}

/** Marks a place of the axis on all lines, or on those that stand out. */
export function Crosshair({ place, axis, x, strips, chosen }: CrosshairProps) {
  const at = x.pixelOf(place);
  return (
    <g className="sm-crosshair">
      {strips.map(({ unit, top, height, y, lines }) => (
        <g key={unit} transform={`translate(0 ${top})`}>
          <line x1={sharp(at)} x2={sharp(at)} y2={height} />
          {lines.map((line) => {
            if (chosen !== undefined && line.run && line.run.run !== chosen) return null;
            const value = valueAt(line, place, axis);
            const level = value === undefined ? -1 : y.pixelOf(value);
            if (level < 0 || level > height) return null;
            return <circle key={lineKey(line)} cx={at} cy={level} r={4} fill={colorOf(line)} />;
          })}
        </g>
      ))}
    </g>
  );
}
