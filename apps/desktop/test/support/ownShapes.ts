import { screen, within } from "@testing-library/react";

import type { ComponentModel, Project, SimilarPart } from "../../src/shared/contract";
import { ITEMS } from "./electronics";

/** The footprint of the sample's resistors, which has the 3D shapes that a test gives it. */
export const R_0603 = { type: "footprint", id: ITEMS.resistorFootprint } as const;
export const CHOOSE = "Choose a file…";

export const shape = (file: string, origin?: ComponentModel["origin"]): ComponentModel => ({
  file,
  copy: null,
  ...(origin && { origin }),
  offset: [0, 0, 0],
  rotation: [0, 0, 0],
  scale: [1, 1, 1],
});
export const fromFile = (file: string, source = "", license = "") => shape(file, { type: "file", source, license });
export const KICAD = shape("Resistor_SMD.3dshapes/R_0603_1608Metric.step");

/** Footprints of KiCad that are similar to that of the resistors. */
export const [NARROW, WIDE] = ["Resistor_SMD:R_Narrow", "Resistor_SMD:R_Wide"] as const;
export const similar = (name: string, has_same_body: boolean): SimilarPart => ({
  name,
  shape: shape(`${name.replace(":", ".3dshapes/")}.step`, { type: "similar", instead_of: KICAD.file }),
  has_same_body,
  is_same_kind: true,
});

const resistorIn = ({ footprints }: Project) => {
  const known = footprints.find(({ id }) => id === R_0603.id);
  if (!known) throw new Error("The sample has no footprint for resistors.");
  return known;
};

export const withShapes =
  (...models: ComponentModel[]) =>
  (project: Project) => {
    resistorIn(project).models = structuredClone(models);
  };
export const shapesIn = ({ project }: { project: Project }): ComponentModel[] => resistorIn(project).models;

export const group = () => screen.getByRole("group", { name: "3D shape" });
const lines = () => within(group()).queryAllByRole("listitem");

/** What belongs to one of the shapes. */
export function lineOf(index: number) {
  const line = lines()[index];
  if (!line) throw new Error(`There is no 3D shape ${index}.`);
  return within(line);
}

/** Each shape with what is said about it. */
export const shapes = () =>
  lines().map((line) => [...(line.querySelector(".sh-words")?.children ?? [])].map(({ textContent }) => textContent));
