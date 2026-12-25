import type { Caption, LooseFootprint } from "../../../shared/contract";
import { LONGEST, saying, TITLES } from "../../../shared/model/captions";
import { TextProperty } from "../../../shared/ui";
import { correct } from "../corrections";
import { draw } from "../model/edits";
import type { OpenBoard } from "../model/open";

interface CaptionPropertyProps {
  open: OpenBoard;
  loose: LooseFootprint;
  caption: Caption;
}

/** What a footprint without a component is called, or its value. */
export const CaptionProperty = ({ open, loose, caption }: CaptionPropertyProps) => (
  <TextProperty
    label={TITLES[caption]}
    value={loose[caption]}
    maxLength={LONGEST[caption]}
    send={(next) => correct(open.board.id, [draw({ loose: [{ ...loose, ...saying(caption, next) }] })], `Change ${caption}`)}
  />
);
