import type { CircuitEdit, Component, FootprintId, Page } from "../../../shared/contract";

type Marks = Pick<Page, "wires" | "labels" | "supplies" | "texts">;

/** Puts these on the page in place of those with the same id. */
export const drawnAnew = ({ id }: Page, marks: Partial<Marks>): CircuitEdit => ({
  type: "draw",
  page: id,
  wires: [],
  labels: [],
  supplies: [],
  texts: [],
  ...marks,
});

/** Leaves all other details of these components as they are. */
export const withFootprint = (components: Component[], footprint: FootprintId | null): CircuitEdit[] =>
  components.map(({ id, reference, value, fitted, presence, fields }) => ({
    type: "set_details",
    component: id,
    details: { reference, value, footprint, fitted, presence, fields },
  }));
