import type { Component, Placement } from "../../../shared/contract";
import { CounterpartButton } from "../../../shared/flat/Counterpart";
import { componentFacts, statusFact } from "../../../shared/flat/facts";
import { Button, Facts } from "../../../shared/ui";
import { change } from "../changes";
import type { OpenBoard } from "../model/open";
import { takeUp } from "../subjects";
import { BoxInSpace } from "./BoxInSpace";
import { PadNets } from "./PadNets";
import { StandFields } from "./StandFields";

interface ComponentDetailsProps {
  open: OpenBoard;
  component: Component;
  /** Missing as long as the component lies beside the board. */
  placement: Placement | undefined;
}

/** Where a component stands. What it is gets changed in the circuit. */
export function ComponentDetails({ open, component, placement }: ComponentDetailsProps) {
  const { id, footprint, fitted } = component;
  const item = `component:${id}`;
  const takeOff = () => change(open.board.id, [{ type: "take_off", components: [id] }], "Take off the board");
  return (
    <div className="fl-form">
      <Facts facts={[...componentFacts(open.project, component), ...statusFact(!fitted && "not fitted", !placement && "no place yet")]} />
      <BoxInSpace open={open} item={item} footprint={footprint} />
      {placement ? (
        <>
          <StandFields open={open} standings={{ placements: [placement], loose: [] }} />
          <Button onClick={() => void takeOff()}>Take off the board</Button>
        </>
      ) : (
        <Button disabled={footprint === null} onClick={() => takeUp(open, item)}>
          Place on the board
        </Button>
      )}
      <CounterpartButton sought={{ component: id }} />
      <PadNets open={open} item={item} footprint={footprint} />
    </div>
  );
}
