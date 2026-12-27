import { useEffect, useState } from "react";

import type { ProjectPart } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import { onItemChanged } from "../../../shared/state/session";
import { type Reply, useReply } from "../../../shared/state/useReply";

/** What has a picture by itself. */
export type DrawnPart = Exclude<ProjectPart, { type: "component" }>;

/** The latest picture of a part as the project has it. `unit` counts from 1. */
export function usePartPicture(id: string, part: DrawnPart, unit: number): Reply<Uint8Array> | undefined {
  const { type } = part;
  const [version, setVersion] = useState(0);
  useEffect(() => onItemChanged({ type, id }, () => setVersion((latest) => latest + 1)), [type, id]);
  return useReply(`${id} ${unit} ${version}`, () => backend.library.partScene(part, unit));
}
