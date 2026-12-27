import type { ReactNode } from "react";

import { PicturePane } from "../../../shared/flat/PicturePane";
import { type DrawnPart, usePartPicture } from "./usePartPicture";

interface PartPictureProps {
  id: string;
  part: DrawnPart;
  name: string;
  /** From 1 on. */
  unit: number;
  /** What stands out, as the picture calls it. */
  marked: string | undefined;
  onPick(item: string): void;
  options?: ReactNode;
}

export function PartPicture({ id, part, name, unit, ...pointing }: PartPictureProps) {
  const reply = usePartPicture(id, part, unit);
  return (
    <div className="lb-picture">
      <PicturePane picture={reply?.value} view={`${id} ${unit}`} label={`Picture of ${name}`} {...pointing} />
      {reply?.failure && <p className="lb-no-picture">There is no picture. {reply.failure.message}</p>}
    </div>
  );
}
