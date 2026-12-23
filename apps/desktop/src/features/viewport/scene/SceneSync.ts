import type { ModelRef, SceneHeader } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import type { Renderer } from "../renderer/types";

type SceneTarget = Pick<Renderer, "setScene" | "updateBodies" | "removeBody">;

export interface SyncResult {
  revision: number;
  /** A different model is shown now, so the camera should frame it. */
  isNewModel: boolean;
  bodyCount: number;
}

/** Keeps the renderer's bodies equal to the session's, fetching only what differs. */
export class SceneSync {
  private known: Record<string, string> = {};
  private shown: string | undefined;
  private queue: Promise<unknown> = Promise.resolve();

  constructor(private readonly target: SceneTarget) {}

  /** Calls run one after the other, because each depends on what the previous one left. */
  sync(model: ModelRef): Promise<SyncResult> {
    const result = this.queue.then(() => this.update(model));
    this.queue = result.catch(() => undefined);
    return result;
  }

  private async update(model: ModelRef): Promise<SyncResult> {
    const key = `${model.type}/${model.id}`;
    const isNewModel = key !== this.shown;
    const known = isNewModel ? {} : this.known;
    const { header, bodies } = await backend.query.sceneChanges(model, known);
    if (isNewModel) this.target.setScene(bodies);
    else this.applyDifference(header, bodies);
    this.known = Object.fromEntries(header.bodies.map(({ id, hash }) => [id, hash]));
    this.shown = key;
    return { revision: header.revision, isNewModel, bodyCount: header.bodies.length };
  }

  private applyDifference(header: SceneHeader, bodies: Uint8Array): void {
    const present = new Set(header.bodies.map(({ id }) => id));
    for (const id of Object.keys(this.known)) if (!present.has(id)) this.target.removeBody(id);
    if (header.bodies.some(({ id, hash }) => this.known[id] !== hash)) this.target.updateBodies(bodies);
  }
}
