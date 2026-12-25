import type { ModelRef, SceneHeader } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import type { Renderer } from "../../../shared/renderer/types";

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

  /** The ids of all bodies in the picture that start like this. */
  bodiesOf(start: string): string[] {
    return Object.keys(this.known).filter((id) => id.startsWith(start));
  }

  private async update(model: ModelRef): Promise<SyncResult> {
    const key = `${model.type}/${model.id}`;
    const isNewModel = key !== this.shown;
    const header = isNewModel ? await this.showAll(model) : await this.showDifference(model);
    this.known = Object.fromEntries(header.bodies.map(({ id, hash }) => [id, hash]));
    this.shown = key;
    return { revision: header.revision, isNewModel, bodyCount: header.bodies.length };
  }

  private async showAll(model: ModelRef): Promise<SceneHeader> {
    const { header, bodies } = await backend.query.sceneChanges(model, {});
    this.target.setScene(bodies);
    return header;
  }

  private async showDifference(model: ModelRef): Promise<SceneHeader> {
    const { header, bodies } = await backend.query.sceneChanges(model, this.known);
    try {
      if (header.bodies.some(({ id, hash }) => this.known[id] !== hash)) this.target.updateBodies(bodies);
    } catch {
      // It leaves out shapes that the renderer should have. When one is missing there, only everything helps.
      return this.showAll(model);
    }
    // Only now, because the new bodies can have the shape of one that goes.
    const present = new Set(header.bodies.map(({ id }) => id));
    for (const id of Object.keys(this.known)) if (!present.has(id)) this.target.removeBody(id);
    return header;
  }
}
