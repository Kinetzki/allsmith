import type { LibraryItem } from "../../shared/contract";
import { PicturePane } from "../../shared/flat/PicturePane";
import type { Reply } from "../../shared/state/useReply";
import { ErrorNote } from "../../shared/ui";
import { PadTable } from "./PadTable";
import { PinTable } from "./PinTable";

interface PartViewProps {
  part: Reply<LibraryItem> | undefined;
  picture: Reply<Uint8Array> | undefined;
}

/** What a part of the library looks like, and its pins or pads. */
export function PartView({ part, picture }: PartViewProps) {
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
      {item && <Content item={item} />}
    </div>
  );
}

function Content({ item }: { item: LibraryItem }) {
  if (item.type === "footprint") {
    return (
      <>
        <p>{item.footprint.description}</p>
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
