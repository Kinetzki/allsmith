import type { ReactNode } from "react";

import { UPRIGHT } from "../../shared/flat/hold";
import { PartChoice } from "../../shared/flat/PartChoice";
import { TypingForm } from "../../shared/flat/TypingForm";
import { chooseSymbol } from "./choosing";
import { type CircuitTool, editor } from "./editor";
import type { OpenPage } from "./model/open";
import { supplyKinds } from "./model/supplies";
import { SupplyPalette } from "./SupplyPalette";
import type { Naming } from "./tools/netName";
import { useNetNames } from "./useNetNames";

const become = (tool: CircuitTool) => editor.set({ tool });

/** What the open tool has to be told. It stays in sight, so that something else can be placed at any time. */
export function optionsOf(tool: CircuitTool, open: OpenPage, onEscape: () => void): ReactNode {
  switch (tool.type) {
    case "place":
      return <PartChoice name={tool.doing.chosen?.symbol} onChoose={() => void chooseSymbol()} />;
    case "net_name":
      return <NetNameForm key={tool.type} doing={tool.doing} open={open} onEscape={onEscape} />;
    case "text":
      return (
        <TypingForm
          key={tool.type}
          label="Text"
          hint="Shift+Enter begins a new line."
          state={tool.doing}
          onType={(typed) => become({ type: "text", doing: { ...tool.doing, typed } })}
          onEscape={onEscape}
          hasLines
        />
      );
    case "supply":
      return (
        <SupplyPalette
          state={tool.doing}
          kinds={supplyKinds(open.project, open.circuit)}
          onChoose={(kind) => become({ type: "supply", doing: { kind, hold: UPRIGHT } })}
          onMore={() => void chooseSymbol("power:")}
        />
      );
    default:
      return undefined;
  }
}

function NetNameForm({ doing, open, onEscape }: { doing: Naming; open: OpenPage; onEscape(): void }) {
  const suggestions = useNetNames(open);
  return (
    <TypingForm
      label="Net name"
      state={doing}
      onType={(typed) => become({ type: "net_name", doing: { ...doing, typed } })}
      onEscape={onEscape}
      suggestions={suggestions}
    />
  );
}
