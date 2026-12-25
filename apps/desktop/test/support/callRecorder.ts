/** Writes down what a stand-in renderer is told, and refuses to be used after it was freed, like a real one. */
export abstract class CallRecorder {
  readonly calls: { name: string; args: unknown[] }[] = [];
  /** Why drawing no longer works. */
  failure: Error | undefined;
  isFree = false;

  constructor(readonly backend: "webgpu" | "webgl2" = "webgpu") {}

  render(): void {
    this.check();
    this.calls.push({ name: "render", args: [] });
    if (this.failure) throw this.failure;
  }

  free(): void {
    this.check();
    this.isFree = true;
  }

  names(): string[] {
    return this.calls.map(({ name }) => name);
  }

  count(name: string): number {
    return this.names().filter((other) => other === name).length;
  }

  last(name: string): unknown[] | undefined {
    return this.calls.filter((call) => call.name === name).at(-1)?.args;
  }

  protected record(name: string) {
    return (...args: unknown[]): void => {
      this.check();
      this.calls.push({ name, args });
    };
  }

  protected check(): void {
    if (this.isFree) throw new Error("null pointer passed to rust");
  }
}
