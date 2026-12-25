import type { SceneRequest } from "../contract";
import { backend } from "../ipc/backend";
import { useSession } from "./session";
import { type Reply, useReply } from "./useReply";

/** The names of the nets of these items on a page or board, in their order, asked for again after every change. */
export function useNets(request: SceneRequest, items: string[]): Reply<(string | null)[]> | undefined {
  const revision = useSession(({ snapshot }) => snapshot?.revision);
  return useReply(JSON.stringify([revision, request, items]), () => backend.query.nets(request, items));
}
