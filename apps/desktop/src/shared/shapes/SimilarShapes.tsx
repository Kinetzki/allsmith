import { useEffect, useState } from "react";

import type { DisplayUnits, Footprint, LibraryRef, SimilarPart } from "../contract";
import { backend } from "../ipc/backend";
import { type Failure, toFailure } from "../ipc/failure";
import { type Reply, useReply } from "../state/useReply";
import { Button, ErrorNote } from "../ui";
import { formatLengthWithUnit } from "../units/length";

interface SimilarShapesProps {
  footprint: Footprint;
  units: DisplayUnits;
  disabled: boolean;
  onChoose(name: LibraryRef): void;
}

/** KiCad's footprints whose 3D shapes fit on this one, the best first. */
export function SimilarShapes({ footprint, units, disabled, onChoose }: SimilarShapesProps) {
  const { id, name, models } = footprint;
  const reply = useReply(id, async (asked) => (await backend.query.similarShapes([asked]))[asked] ?? []);
  const parts = reply?.question === id ? reply.value : undefined;
  const heights = useHeights(id, parts);
  if (reply?.failure) return <ErrorNote>{reply.failure.message}</ErrorNote>;
  if (!parts) return null;
  if (parts.length === 0) return <p>KiCad has no 3D shape that fits on {name}.</p>;
  const isUsed = ({ shape }: SimilarPart) =>
    models.some(({ file, origin }) => origin?.type === "similar" && file === shape.file);
  return (
    <ul className="sh-similar" aria-label="Similar shapes">
      {parts.map((part) => (
        <li key={part.name}>
          <div className="sh-words">
            <span title={part.name}>{part.name.slice(part.name.indexOf(":") + 1)}</span>
            <span className="sh-origin">{[remarkOn(heights[part.name], units), sameBody(part)].filter(Boolean).join(", ")}</span>
          </div>
          {isUsed(part) ? (
            <span className="sh-origin">In use</span>
          ) : (
            <Button disabled={disabled} aria-label={`Use the shape of ${part.name}`} onClick={() => onChoose(part.name)}>
              Use
            </Button>
          )}
        </li>
      ))}
    </ul>
  );
}

const sameBody = ({ has_same_body }: SimilarPart) => has_same_body && "only the pad below differs";

function remarkOn(height: Reply<number> | undefined, units: DisplayUnits): string {
  if (height?.value !== undefined) return `${formatLengthWithUnit(height.value, units)} high`;
  return height ? "its height cannot be read" : "height …";
}

/** One after the other, because a file has to be read for each. */
function useHeights(footprint: string, parts: SimilarPart[] | undefined): Record<LibraryRef, Reply<number>> {
  const [heights, setHeights] = useState<Record<LibraryRef, Reply<number>>>({});
  useEffect(() => {
    let isWanted = true;
    void (async () => {
      for (const { name } of parts ?? []) {
        const answer = await heightOf(footprint, name);
        if (!isWanted) return;
        setHeights((known) => ({ ...known, [name]: { question: name, ...answer } }));
      }
    })();
    return () => {
      isWanted = false;
    };
  }, [footprint, parts]);
  return heights;
}

async function heightOf(footprint: string, name: LibraryRef): Promise<{ value: number } | { failure: Failure }> {
  try {
    return { value: await backend.query.similarHeight(footprint, name) };
  } catch (cause) {
    return { failure: toFailure(cause) };
  }
}
