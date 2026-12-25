import type { SceneRequest } from "../contract";
import { backend } from "../ipc/backend";
import type { FlatRenderer } from "../renderer/types";
import { session } from "../state/session";

interface Picture extends Pick<FlatRenderer, "marks" | "clear"> {
  /** `revision` is that of the project which the picture has at least. */
  update(bytes: Uint8Array, revision: number): void;
}

interface Waiting {
  request: SceneRequest;
  outcome: Promise<boolean>;
}

/** What a request shows, whichever layers it asks for. */
const subjectOf = (request: SceneRequest) =>
  request.type === "page" ? `${request.circuit}/${request.page}` : request.board;

/** Keeps a picture equal to a page or board of the project, fetching only what differs. */
export class SceneFeed {
  /** A new object for everything that is opened, so that an answer can tell whether it is still wanted. */
  private opened: { subject: string } | undefined;
  private waiting: Waiting | undefined;
  private latest: Promise<unknown> = Promise.resolve();

  constructor(private readonly picture: Picture) {}

  /**
   * Asks for one scene after the other, because each depends on what the previous one left. Calls that
   * come meanwhile share the next one. Resolves to `false` when something else was opened before the answer.
   */
  show(request: SceneRequest): Promise<boolean> {
    const subject = subjectOf(request);
    if (subject !== this.opened?.subject) {
      this.opened = { subject };
      this.picture.clear();
    }
    if (this.waiting) this.waiting.request = request;
    else this.waiting = this.enqueue(request);
    return this.waiting.outcome;
  }

  private enqueue(request: SceneRequest): Waiting {
    const waiting: Waiting = {
      request,
      outcome: this.latest.then(() => {
        this.waiting = undefined;
        return this.refresh(waiting.request);
      }),
    };
    this.latest = waiting.outcome.catch(() => undefined);
    return waiting;
  }

  private async refresh(request: SceneRequest): Promise<boolean> {
    const { opened } = this;
    const revision = session.get().snapshot?.revision ?? 0;
    const update = await backend.query.flatSceneChanges(request, this.picture.marks());
    if (opened !== this.opened) return false;
    try {
      this.picture.update(update, revision);
    } catch (cause) {
      console.warn("An update did not fit the picture, which is loaded again as a whole.", cause);
      const everything = await backend.query.flatSceneChanges(request, {});
      if (opened !== this.opened) return false;
      this.picture.update(everything, revision);
    }
    return true;
  }
}
