import type { LibraryItem, ShapeInSight } from "../../shared/contract";
import { PicturePane } from "../../shared/flat/PicturePane";
import type { Reply } from "../../shared/state/useReply";
import { ErrorNote } from "../../shared/ui";
import { countsInWords } from "../../shared/units/count";
import { PadTable } from "./PadTable";
import { PinTable } from "./PinTable";

interface PartViewProps {
  part: Reply<LibraryItem> | undefined;
  picture: Reply<Uint8Array> | undefined;
  /** Of a footprint. */
  shape: Reply<ShapeInSight> | undefined;
}

/** What a part of the library looks like, and its pins or pads. */
export function PartView({ part, picture, shape }: PartViewProps) {
  const { question: name = "", value: item, failure } = part ?? {};
  // The picture stays there even while it is not seen, because starting a renderer takes a moment.
  return (
    <div className="lb-part" role="region" aria-label={name} hidden={!part}>
      <h3>{name}</h3>
      <div className="lb-picture">
        <PicturePane picture={picture?.value} label={`Picture of ${name}`} />
        {picture?.failure && <p className="lb-no-picture">There is no picture. {picture.failure.message}</p>}
      </div>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
      {item && <Content item={item} shape={shape?.question === name ? shape.value : undefined} />}
    </div>
  );
}

function inSight(shape: ShapeInSight): string {
  switch (shape.type) {
    case "own":
      return "its own";
    case "similar":
      return `that of ${shape.name}, where only the pad below differs`;
    case "missing":
      if (shape.similar === 0) return "none, so it gets a simple body";
      return `none, but ${countsInWords([[shape.similar, "similar one"]])} can be chosen in the project`;
    case "nothing":
      return "none, because nothing stands on the board for it";
  }
}

function Content({ item, shape }: { item: LibraryItem; shape: ShapeInSight | undefined }) {
  if (item.type === "footprint") {
    return (
      <>
        <p>{item.footprint.description}</p>
        <p className="lb-proposed">{shape && `3D shape: ${inSight(shape)}`}</p>
        <PadTable pads={item.footprint.pads} />
      </>
    );
  }
  const { description, footprint } = item.symbol;
  return (
    <>
      <p>{description}</p>
      <p className="lb-proposed">Proposed footprint: {footprint ?? "none"}</p>
      <PinTable symbol={item.symbol} />
    </>
  );
}
