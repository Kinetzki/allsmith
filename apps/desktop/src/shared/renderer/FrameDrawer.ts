/** Draws with the next frame after something changed, and never again once drawing has failed. */
export class FrameDrawer {
  private frame: number | undefined;
  private isStopped = false;

  /** `onLost` is told why when the picture can no longer be drawn. */
  constructor(
    private readonly draw: () => void,
    private readonly onLost: (reason: unknown) => void,
  ) {}

  invalidate(): void {
    if (this.isStopped) return;
    this.frame ??= requestAnimationFrame(() => {
      this.frame = undefined;
      try {
        this.draw();
      } catch (cause) {
        this.isStopped = true;
        this.onLost(cause);
      }
    });
  }

  stop(): void {
    this.isStopped = true;
    if (this.frame !== undefined) cancelAnimationFrame(this.frame);
  }
}
