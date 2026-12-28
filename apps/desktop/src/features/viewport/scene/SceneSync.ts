import type { SceneHeader, ShownModel } from "../../../shared/contract";
import { backend } from "../../../shared/ipc/backend";
import type { Renderer } from "../../../shared/renderer/types";

type SceneTarget = Pick<Renderer, "setScene" | "updateBodies" | "removeBody" | "setWays">;

export interface SyncResult {
  revision: number;
  /** A different model is shown now, so the camera should frame it. */
  isNewModel: boolean;
  bodyCount: number;
  /** Why a board by itself has no body, if it has none. */
  withoutBody: string | null;
}

/** Keeps the renderer's bodies equal to the session's, fetching only what differs. */
export class SceneSync {
  private known: Record<string, string> = {};
  private shown: string | undefined;
  private queue: Promise<unknown> = Promise.resolve();

  constructor(private readonly target: SceneTarget) {}

  /**
   * Calls run one after the other, because each depends on what the previous one left. `isExploded` is for an assembly
   * that is to be pulled apart. Where its parts go comes with the bodies, so that both are of the same version.
   */
  sync(model: ShownModel, isExploded = false): Promise<SyncResult> {
    const result = this.queue.then(() => this.update(model, isExploded));
    this.queue = result.catch(() => undefined);
    return result;
  }

  /** The ids of all bodies in the picture that start like this. */
  bodiesOf(start: string): string[] {
    return Object.keys(this.known).filter((id) => id.startsWith(start));
  }

  private async update(model: ShownModel, isExploded: boolean): Promise<SyncResult> {
    const key = `${model.type}/${model.id}`;
    const isNewModel = key !== this.shown;
    const known = isNewModel ? {} : this.known;
    let { header, bodies } = await backend.query.sceneChanges(model, known, isExploded);
    if (isNewModel) this.target.setScene(bodies);
    else if (!this.showDifference(header, bodies)) {
      ({ header, bodies } = await backend.query.sceneChanges(model, {}, isExploded));
      this.target.setScene(bodies);
    }
    // Nothing is waited for from here on, so that no frame shows new bodies on old ways.
    this.known = Object.fromEntries(header.bodies.map(({ id, hash }) => [id, hash]));
    this.shown = key;
    if (isExploded) {
      const beginnings = header.ways.map(({ beginning }) => beginning);
      this.target.setWays(beginnings, new Float32Array(header.ways.flatMap(({ way }) => way)));
    }
    const { revision, bodies: present, without_body: withoutBody } = header;
    return { revision, isNewModel, bodyCount: present.length, withoutBody };
  }

  /**
   * Says whether the renderer had everything that the app has left out because it should be there. If not, only the
   * whole scene helps.
   */
  private showDifference(header: SceneHeader, bodies: Uint8Array): boolean {
    try {
      if (header.bodies.some(({ id, hash }) => this.known[id] !== hash)) this.target.updateBodies(bodies);
    } catch {
      return false;
    }
    // Only now, because the new bodies can have the shape of one that goes.
    const present = new Set(header.bodies.map(({ id }) => id));
    for (const id of Object.keys(this.known)) if (!present.has(id)) this.target.removeBody(id);
    return true;
  }
}
