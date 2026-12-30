import type { NetName, Pad, Track } from "../../../shared/contract";
import { Button, oncePerDoubleClick } from "../../../shared/ui";
import { type FormName, openForm } from "../editor";
import { turnFlat } from "../look/look";
import type { OpenBoard } from "../model/open";
import { NetButton } from "../nets/NetButton";
import { workFromMenu } from "../work/work";
import { netsToJoin, shieldsFor } from "./chosen";

interface FormButtonProps {
  open: OpenBoard;
  form: FormName;
  /** Why the form would lead nowhere. */
  lack?: string | undefined;
  children: string;
}

/** Leads to a form that asks for the rest. Forms stand over the flat board. */
function FormButton({ open, form, lack, children }: FormButtonProps) {
  const show = () => {
    turnFlat(open.board.id);
    openForm(form);
  };
  return (
    <Button disabled={lack !== undefined} title={lack} onClick={show}>
      {children}
    </Button>
  );
}

export const StitchButton = ({ open, net }: { open: OpenBoard; net: NetName }) => (
  <FormButton
    open={open}
    form="stitch"
    lack={netsToJoin(open.board).includes(net) ? undefined : "Needs copper areas of this net on two layers"}
  >
    Stitch with vias…
  </FormButton>
);

export const LineButton = ({ open, tracks }: { open: OpenBoard; tracks: Track[] }) => (
  <FormButton
    open={open}
    form="line"
    lack={shieldsFor(open.board, tracks).length > 0 ? undefined : "Needs another net with copper areas on two layers"}
  >
    Line with vias…
  </FormButton>
);

/** What can be done with the tracks and vias of a net. */
export function LaidButtons({ open, net }: { open: OpenBoard; net: NetName }) {
  const { id, tracks, vias } = open.board;
  const isMeant = (piece: { net: NetName | null }) => piece.net === net;
  const cleanUp = () => {
    turnFlat(id);
    workFromMenu(open, { type: "clean_up", nets: [net] });
  };
  return (
    <>
      <FormButton open={open} form="widen" lack={tracks.some(isMeant) ? undefined : "This net has no tracks"}>
        Widen tracks…
      </FormButton>
      <Button
        disabled={!tracks.some(isMeant) && !vias.some(isMeant)}
        title="Removes doubled tracks, loose ends and vias that join nothing"
        onClick={oncePerDoubleClick(cleanUp)}
      >
        Clean up tracks
      </Button>
    </>
  );
}

/** What can be done with a pad that has a net. Vias only fit under one without a hole of its own. */
export const PadButtons = ({ open, pad, net }: { open: OpenBoard; pad: Pad; net: NetName | null | undefined }) => (
  <>
    <NetButton net={net} />
    {net && pad.kind === "surface" && (
      <FormButton open={open} form="heat">
        Set vias under it…
      </FormButton>
    )}
  </>
);
