import { useMemo } from "react";

import { LONGEST_NAME } from "../../../shared/model/limits";
import { type Send, TextProperty } from "../../../shared/ui";
import { netsOf, whyNoNet } from "../model/nets";
import type { OpenBoard } from "../model/open";

interface NetPropertyProps {
  open: OpenBoard;
  label?: string;
  /** `null` for none, and nothing when several things differ in it. */
  value: string | null | undefined;
  send: Send<string | null>;
}

/** The net of some copper. An empty input takes it off its net. */
export function NetProperty({ open: { project, board }, label = "Net", value, send }: NetPropertyProps) {
  const nets = useMemo(() => netsOf(project, board), [project, board]);
  return (
    <TextProperty
      label={label}
      value={value === null ? "" : value}
      suggestions={nets}
      maxLength={LONGEST_NAME}
      send={async (net) => whyNoNet(nets, net) ?? send(net || null)}
    />
  );
}
