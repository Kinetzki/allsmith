import type { CuttingLine } from "../../../shared/contract";
import { closedPathOf, CUTTING_LABEL, pathOf } from "./geometry";
import { PaperText } from "./PaperText";

/** Shows where a section cuts the view and which way it looks. */
export function CuttingLineShapes({ cut: { label, line, ends } }: { cut: CuttingLine }) {
  return (
    <g className="dw-cutting">
      <path className="dw-cutting-line" d={pathOf([line])} />
      <path className="dw-cutting-ends" d={pathOf(ends.flatMap(({ stroke, shaft }) => [stroke, shaft]))} />
      <path className="dw-arrows" d={closedPathOf(ends.map(({ head }) => head))} />
      {label !== "" &&
        ends.map(({ label_at: [x, y] }, index) => (
          <PaperText key={index} at={[x, y - CUTTING_LABEL / 2]} size={CUTTING_LABEL} anchor="middle">
            {label}
          </PaperText>
        ))}
    </g>
  );
}
