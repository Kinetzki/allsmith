interface App<Q, P> {
  ask(question: Q): Promise<P>;
  isSame(a: Q, b: Q): boolean;
  show(preview: P, question: Q): void;
  /** Told why there is no answer. The same question is not asked again. */
  fail(cause: unknown, question: Q): void;
}

/**
 * Asks the app what a click would do while the pointer moves. One question is on its way at a time, and the next one
 * is about the latest place, so that a slow answer never holds up the pointer.
 */
export class Previews<Q, P> {
  private wanted: Q | undefined;
  private latest: { question: Q; preview: P | undefined } | undefined;
  private onItsWay: Promise<unknown> | undefined;
  /** Rises when all that is known or on its way no longer counts. */
  private round = 0;
  private pauses = 0;

  constructor(private readonly app: App<Q, P>) {}

  /** The preview for this is shown as soon as it is there, unless something else is wanted by then. */
  follow(question: Q): void {
    this.wanted = question;
    void this.catchUp();
  }

  /** The preview for exactly this. Whatever is on its way for another place is thrown away. */
  async exactly(question: Q): Promise<P | undefined> {
    if (this.latest && this.app.isSame(this.latest.question, question)) return this.latest.preview;
    this.round += 1;
    while (this.onItsWay) await this.onItsWay;
    return this.ask(question);
  }

  /** What was asked before no longer counts, because a click has changed what it was about. */
  outdate(): void {
    this.round += 1;
    this.latest = undefined;
  }

  /** Follows the pointer again when this is done. */
  async pausedWhile<T>(run: () => Promise<T>): Promise<T> {
    this.pauses += 1;
    try {
      return await run();
    } finally {
      this.pauses -= 1;
      void this.catchUp();
    }
  }

  private async catchUp(): Promise<void> {
    while (this.wanted !== undefined && !this.onItsWay && this.pauses === 0) {
      if (this.latest && this.app.isSame(this.latest.question, this.wanted)) return;
      await this.ask(this.wanted);
    }
  }

  private async ask(question: Q): Promise<P | undefined> {
    const { round } = this;
    const answer = this.app.ask(question).catch((cause: unknown) => {
      if (round === this.round) this.app.fail(cause, question);
      return undefined;
    });
    this.onItsWay = answer;
    const preview = await answer;
    this.onItsWay = undefined;
    if (round !== this.round) return undefined;
    this.latest = { question, preview };
    if (preview !== undefined) this.app.show(preview, question);
    return preview;
  }
}
