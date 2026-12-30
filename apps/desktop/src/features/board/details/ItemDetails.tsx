import type { ReactNode } from "react";

import { type Fact, Facts } from "../../../shared/ui";
import { PadButtons } from "../copper/CopperButtons";
import { captionFacts, courseFacts, reachFact } from "../model/details";
import type { BoardItem } from "../model/items";
import type { OpenBoard } from "../model/open";
import { NetDetails } from "../nets/NetDetails";
import { AreaDetails } from "./AreaDetails";
import { CaptionDetails } from "./CaptionDetails";
import { ComponentDetails } from "./ComponentDetails";
import { CopperDetails } from "./CopperDetails";
import { DrawingDetails } from "./DrawingDetails";
import { LooseDetails } from "./LooseDetails";
import { PadDetails } from "./PadDetails";
import { TextDetails } from "./TextDetails";

interface ItemDetailsProps {
  open: OpenBoard;
  /** As the picture calls it. */
  name: string;
  item: BoardItem;
  /** What there is to say about it without changing it. */
  facts: Fact[];
}

/** Everything that can be corrected about one thing on the board. */
export function ItemDetails({ open, name, item, facts }: ItemDetailsProps): ReactNode {
  switch (item.type) {
    case "component":
      return <ComponentDetails open={open} component={item.component} placement={item.placement} />;
    case "loose":
      return <LooseDetails open={open} loose={item.loose} />;
    case "caption":
      return <CaptionDetails open={open} item={item} facts={captionFacts(open.project, item)} />;
    case "loose_pad":
      return (
        <div className="fl-form">
          <Facts facts={facts} />
          <PadButtons open={open} pad={item.pad} net={item.loose.pads[item.pad.number]} />
        </div>
      );
    case "pad":
      return <PadDetails open={open} item={name} pad={item.pad} facts={facts} />;
    case "track":
      return <CopperDetails open={open} tracks={[item.track]} vias={[]} facts={courseFacts(item.track, open.project.units)} />;
    case "via":
      return <CopperDetails open={open} tracks={[]} vias={[item.via]} facts={[reachFact(item.via)]} />;
    case "area":
      return <AreaDetails open={open} area={item.area} />;
    case "text":
      return <TextDetails open={open} text={item.text} />;
    case "drawing":
      return <DrawingDetails open={open} drawing={item.drawing} />;
    case "net":
      return <NetDetails open={open} net={item.net} />;
  }
}
