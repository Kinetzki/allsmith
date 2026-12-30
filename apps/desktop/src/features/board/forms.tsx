import type { ReactNode } from "react";

import { useItemSelection } from "../../shared/state/itemSelection";
import { CircleForm, GapForm, GridForm } from "./arranging/ArrangeForms";
import { RepeatForm } from "./arranging/RepeatForm";
import { HeatForm, LineForm, StitchForm } from "./copper/ViaForms";
import { WidenForm } from "./copper/WidenForm";
import type { FormName } from "./editor";
import type { OpenBoard } from "./model/open";
import type { FormProps } from "./work/WishForm";

const FORMS: Record<FormName, (props: FormProps) => ReactNode> = {
  gap: GapForm,
  grid: GridForm,
  circle: CircleForm,
  repeat: RepeatForm,
  stitch: StitchForm,
  line: LineForm,
  heat: HeatForm,
  widen: WidenForm,
};

/** The open form. It works on what is selected by the time it is sent. */
export function OpenForm({ open, name }: { open: OpenBoard; name: FormName }) {
  const selected = useItemSelection((state) => state.selected);
  const Form = FORMS[name];
  return <Form open={open} selected={selected} />;
}
