import type { Leader, RenderedNote } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { fitText } from "../model/fitText";
import { cornersOf, type PlacedText, TEXT } from "./dimensionText";
import { arrowAt, closedPathOf, DOT_RADIUS, pathOf, surround } from "./geometry";
import { PaperText } from "./PaperText";

/** Around a note, so that it is easy to hit. */
const REACH: Vec2 = [1.5, 1.5];

interface NoteShapesProps {
  note: RenderedNote;
  isSelected: boolean;
  /** How far it is being dragged. */
  shift: Vec2;
}

export function NoteShapes({ note, isSelected, shift }: NoteShapesProps) {
  const { id, rows, strokes, circle, leader, problem } = note;
  const isLost = problem !== null;
  const texts = rows.map(({ at, text }): PlacedText => ({ ...fitText(text, TEXT, Infinity), at }));
  return (
    <g
      className={`dw-note${isLost ? " dw-dangling" : ""}${isSelected ? " dw-selected" : ""}`}
      data-note={id}
      role="img"
      aria-label={`${isLost ? "Note that points to nothing" : "Note"}: ${note.text}`}
    >
      {isLost && <title>{problem}</title>}
      {leader && <LeaderShapes leader={leader} shift={shift} />}
      <g transform={`translate(${shift[0]} ${shift[1]})`}>
        <rect {...surround([...texts.flatMap(cornersOf), ...strokes.flat()], REACH)} rx={1} />
        <path className="dw-dimension-lines" d={pathOf(strokes)} />
        {circle && (
          <circle className="dw-dimension-lines" cx={circle.center[0]} cy={circle.center[1]} r={circle.radius} />
        )}
        {texts.map(({ text, ...placed }, index) => (
          <PaperText key={index} {...placed}>
            {text}
          </PaperText>
        ))}
      </g>
    </g>
  );
}

/** What it points to stays where it is while the note is dragged. */
function LeaderShapes({ leader: { line, end }, shift }: { leader: Leader; shift: Vec2 }) {
  const moved = ([x, y]: Vec2): Vec2 => [x + shift[0], y + shift[1]];
  const last = line.length - 1;
  const points = line.map((point, index) => (index === last && end.type !== "lost" ? point : moved(point)));
  const [from, to] = [points[last - 1], points[last]];
  if (!from || !to) return null;
  return (
    <>
      <path className="dw-dimension-lines" d={pathOf([points])} />
      {end.type === "arrow" && <path className="dw-arrows" d={closedPathOf(arrowAt(from, to))} />}
      {end.type === "dot" && <circle className="dw-arrows" cx={to[0]} cy={to[1]} r={DOT_RADIUS} />}
      {end.type === "lost" && (
        <PaperText at={moved([end.mark_at[0], end.mark_at[1] - TEXT / 2])} size={TEXT} anchor="middle">
          ?
        </PaperText>
      )}
    </>
  );
}
