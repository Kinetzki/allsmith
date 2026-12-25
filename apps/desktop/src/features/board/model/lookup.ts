import type { Board, Component, Footprint, FootprintId, Project } from "../../../shared/contract";

/** Those components of the circuit that get a place on the board. */
export const componentsOn = ({ circuits }: Project, board: Board): Component[] =>
  circuits.find(({ id }) => id === board.circuit)?.components.filter(({ presence }) => presence.on_board) ?? [];

export const footprintOf = ({ footprints }: Project, id: FootprintId | null): Footprint | undefined =>
  footprints.find((footprint) => footprint.id === id);
