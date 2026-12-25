import type { PageItem } from "../model/items";
import type { OpenPage } from "../model/open";
import { CaptionDetails } from "./CaptionDetails";
import { ComponentDetails } from "./ComponentDetails";
import { LabelDetails } from "./LabelDetails";
import { PinDetails } from "./PinDetails";
import { SupplyDetails } from "./SupplyDetails";
import { TextDetails } from "./TextDetails";
import { WireDetails } from "./WireDetails";

interface ItemDetailsProps {
  open: OpenPage;
  /** As the picture calls it. */
  name: string;
  item: PageItem;
}

/** Everything that can be corrected about one thing on the page. */
export function ItemDetails({ open, name, item }: ItemDetailsProps) {
  switch (item.type) {
    case "unit":
      return <ComponentDetails open={open} component={item.component} place={item.place} />;
    case "caption":
      return <CaptionDetails open={open} item={item} />;
    case "pin":
      return <PinDetails open={open} name={name} component={item.component} pin={item.pin} />;
    case "supply":
      return <SupplyDetails open={open} supply={item.supply} />;
    case "wire":
      return <WireDetails open={open} name={name} wire={item.wire} />;
    case "label":
      return <LabelDetails open={open} label={item.label} />;
    case "text":
      return <TextDetails open={open} text={item.text} />;
  }
}
