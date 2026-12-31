import { useState } from "react";

import type { BoxedComponent, Project, ShownModel } from "../contract";
import { backend } from "../ipc/backend";
import { componentOf } from "../model/boardComponents";
import { takeSimilarShapes } from "../state/session";
import { useReply } from "../state/useReply";
import { Button, ErrorNote, useAction } from "../ui";
import { countsInWords } from "../units/count";

interface UseSimilarProps {
  project: Project;
  model: ShownModel;
  boxes: BoxedComponent[];
}

/** Gives all footprints a similar shape for which nobody has to look at it first (D133). */
export function UseSimilar({ project, model, boxes }: UseSimilarProps) {
  const { busy, failure, run } = useAction();
  const [isLeft, setLeft] = useState(false);
  const bare = boxes.filter(({ is_loading, is_similar }) => !is_loading && !is_similar);
  const ids = [...new Set(bare.flatMap((box) => componentOf(project, model, box)?.footprint?.id ?? []))].toSorted();
  const reply = useReply(ids.length > 0 ? ids.join(" ") : undefined, (asked) => backend.query.similarShapes(asked.split(" ")));
  const same = ids.filter((id) => reply?.value?.[id]?.[0]?.has_same_body);
  if (same.length === 0 && !failure) return null;
  const use = () => run(async () => setLeft((await takeSimilarShapes(same, null)).changed.length === 0));
  return (
    <div className="bx-similar">
      <p className="bx-remark">
        KiCad has the 3D shape of a part that differs only in the pad below for {countsInWords([[same.length, "footprint"]])}.
      </p>
      <Button disabled={busy} onClick={() => void use()}>
        Use similar shapes
      </Button>
      {isLeft && <p className="bx-remark">None is as high as somebody has entered. They can be chosen one by one.</p>}
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </div>
  );
}
