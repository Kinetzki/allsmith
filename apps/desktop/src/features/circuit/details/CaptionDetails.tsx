import { PLACE_OF } from "../../../shared/model/captions";
import { Button, Facts } from "../../../shared/ui";
import { change } from "../changes";
import type { PageItem } from "../model/items";
import type { OpenPage } from "../model/open";
import { CaptionProperty } from "./CaptionProperty";

interface CaptionDetailsProps {
  open: OpenPage;
  item: Extract<PageItem, { type: "caption" }>;
}

/** The reference or value that a unit shows. */
export function CaptionDetails({ open, item: { caption, component, place } }: CaptionDetailsProps) {
  const step = { type: "place_text", component: component.id, unit: place.unit, which: caption, reset: true } as const;
  return (
    <div className="fl-form">
      <CaptionProperty open={open} component={component} caption={caption} />
      <Facts facts={[["Component", component.reference], ["Page", open.page.name]]} />
      <Button disabled={place[PLACE_OF[caption]] === null} onClick={() => void change(open.circuit.id, [step], "Put back")}>
        Put back
      </Button>
    </div>
  );
}
