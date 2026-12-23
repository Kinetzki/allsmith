import type { Vec2 } from "../../../shared/geometry/vector";

interface PaperTextProps {
  at: Vec2;
  /** Height of a capital in millimetres. */
  size: number;
  /** Stretches the text to the width it has on paper, where the font is another one. */
  width?: number;
  anchor?: "start" | "middle";
  className?: string;
  children: string;
}

const CAPITAL = 0.7;

/** Text upright on the sheet, whose Y axis points up. */
export function PaperText({ at, size, width, anchor = "start", className, children }: PaperTextProps) {
  return (
    <text
      className={className}
      transform={`translate(${at[0]} ${at[1]}) scale(1 -1)`}
      fontSize={size / CAPITAL}
      textAnchor={anchor}
      textLength={width}
      lengthAdjust="spacingAndGlyphs"
    >
      {children}
    </text>
  );
}
