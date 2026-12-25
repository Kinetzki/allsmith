import type { Caption, Component } from "../../../shared/contract";
import { LONGEST, saying, TITLES } from "../../../shared/model/captions";
import { TextProperty } from "../../../shared/ui";
import { correct } from "../corrections";
import type { OpenPage } from "../model/open";

interface CaptionPropertyProps {
  open: OpenPage;
  component: Component;
  caption: Caption;
}

/** What a component is called, or its value. */
export const CaptionProperty = ({ open, component, caption }: CaptionPropertyProps) => (
  <TextProperty
    label={TITLES[caption]}
    value={component[caption]}
    maxLength={LONGEST[caption]}
    send={(next) => {
      const step = { type: "change_component", component: component.id, ...saying(caption, next) } as const;
      return correct(open.circuit.id, [step], `Change ${caption}`);
    }}
  />
);
