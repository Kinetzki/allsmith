import { type ChildProcess, spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { setTimeout as pause } from "node:timers/promises";

const PORTABLE = resolve(import.meta.dirname, "../../../../target/release/bundle/portable/allsmith");
const PROGRAM = join(process.env.ALLSMITH_SHIPPED_FOLDER ?? PORTABLE, "allsmith-desktop.exe");
const IDENTIFIER = "org.allsmith.desktop";
/** In milliseconds. The first start of a new build is slow, because the virus scanner looks at it. */
const PATIENCE = 60_000;

/** Nobody looks at the window, and a browser saves itself the work of drawing one like that. */
const KEEPS_DRAWING = [
  "--disable-features=CalculateNativeWinOcclusion",
  "--disable-backgrounding-occluded-windows",
  "--disable-renderer-backgrounding",
];

export interface Clip {
  x: number;
  y: number;
  width: number;
  height: number;
}

type Answer = { id: number; result?: Record<string, unknown>; error?: { message: string } };
type Notice = { method: string; params: Record<string, unknown> };

/** Asks until there is an answer. */
async function patiently<T>(what: string, ask: () => Promise<T | undefined> | T | undefined): Promise<T> {
  for (const end = Date.now() + PATIENCE; Date.now() < end; await pause(100)) {
    const answer = await ask();
    if (answer !== undefined) return answer;
  }
  throw new Error(`${what} did not come within ${PATIENCE / 1000} seconds`);
}

/** The app that users get, on a desktop that nobody sees, driven through the developer tools of its web view. */
export class ShippedApp {
  /** Everything that a user of the window would call an error, from its console. */
  readonly complaints: string[] = [];
  private readonly waiting = new Map<number, { done: (result: Record<string, unknown>) => void; fail: (cause: Error) => void }>();
  private sent = 0;

  private constructor(
    private readonly starter: ChildProcess,
    private readonly socket: WebSocket,
  ) {
    socket.addEventListener("message", ({ data }) => this.hear(JSON.parse(String(data)) as Answer | Notice));
  }

  /** `home` takes the place of the user's own folder, so that their settings stay as they are. */
  static async start(home: string, project: string): Promise<ShippedApp> {
    if (!existsSync(PROGRAM)) throw new Error(`${PROGRAM} is missing; run \`npm run portable\``);
    const [roaming, local] = [join(home, "AppData/Roaming"), join(home, "AppData/Local")];
    mkdirSync(join(roaming, IDENTIFIER), { recursive: true });
    mkdirSync(local, { recursive: true });
    writeFileSync(join(roaming, IDENTIFIER, "settings.json"), JSON.stringify({ recent: [project] }));

    const script = join(import.meta.dirname, "out-of-sight.ps1");
    const starter = spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script, PROGRAM], {
      stdio: ["pipe", "inherit", "inherit"],
      env: {
        ...process.env,
        USERPROFILE: home,
        APPDATA: roaming,
        LOCALAPPDATA: local,
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: ["--remote-debugging-port=0", ...KEEPS_DRAWING].join(" "),
      },
    });
    try {
      const note = join(local, IDENTIFIER, "EBWebView/DevToolsActivePort");
      const port = await patiently("the web view", () => (existsSync(note) ? readFileSync(note, "utf8").split("\n")[0] : undefined));
      const address = await patiently("the window", async () => {
        const answer = await fetch(`http://127.0.0.1:${port}/json/list`).catch(() => undefined);
        const pages = (await answer?.json()) as { type: string; url: string; webSocketDebuggerUrl: string }[] | undefined;
        return pages?.find(({ type, url }) => type === "page" && url.includes("tauri"))?.webSocketDebuggerUrl;
      });
      const socket = new WebSocket(address);
      await once(socket, "open");
      const app = new ShippedApp(starter, socket);
      for (const domain of ["Runtime", "Log", "Page"]) await app.send(`${domain}.enable`);
      return app;
    } catch (cause) {
      await end(starter);
      throw cause;
    }
  }

  async close(): Promise<void> {
    this.socket.close();
    await end(this.starter);
  }

  /** The value of an expression in the window, also of one that is still to come. */
  async ask<T>(expression: string): Promise<T> {
    const { result, exceptionDetails } = (await this.send("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
    })) as { result: { value: T }; exceptionDetails?: { text: string; exception?: { description?: string } } };
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  }

  /** Calls the app as the window does. */
  call<T>(command: string, args: Record<string, unknown>): Promise<T> {
    return this.ask(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})`);
  }

  /** Where the first thing lies that fits, as soon as it is there. */
  async find(selector: string, text = ""): Promise<Clip> {
    const search = `(() => {
      const found = [...document.querySelectorAll(${JSON.stringify(selector)})].find((one) => one.textContent.includes(${JSON.stringify(text)}));
      if (!found) return null;
      found.scrollIntoView({ block: "nearest" });
      const { x, y, width, height } = found.getBoundingClientRect();
      return { x, y, width, height };
    })()`;
    return patiently(`${selector} ${text}`, async () => (await this.ask<Clip | null>(search)) ?? undefined);
  }

  async click({ x, y, width, height }: Clip): Promise<void> {
    const at = { x: x + width / 2, y: y + height / 2, button: "left", clickCount: 1 };
    await this.point(at.x, at.y);
    await this.send("Input.dispatchMouseEvent", { ...at, type: "mousePressed" });
    await this.send("Input.dispatchMouseEvent", { ...at, type: "mouseReleased" });
  }

  /** To another place at the same height, with the button held. */
  async drag(from: { x: number; y: number }, x: number): Promise<void> {
    const button = { y: from.y, button: "left", clickCount: 1 };
    await this.point(from.x, from.y);
    await this.send("Input.dispatchMouseEvent", { ...button, x: from.x, type: "mousePressed" });
    await this.send("Input.dispatchMouseEvent", { ...button, x, type: "mouseMoved", buttons: 1 });
    await this.send("Input.dispatchMouseEvent", { ...button, x, type: "mouseReleased" });
  }

  async point(x: number, y: number): Promise<void> {
    await this.send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
  }

  /** A letter, alone or together with the control key. */
  async press(letter: string, withControl = false): Promise<void> {
    await this.strike({
      key: letter,
      code: `Key${letter.toUpperCase()}`,
      windowsVirtualKeyCode: letter.toUpperCase().charCodeAt(0),
      ...(withControl ? { modifiers: 2 } : { text: letter }),
    });
  }

  async pressArrow(side: "Left" | "Right"): Promise<void> {
    await this.strike({ key: `Arrow${side}`, code: `Arrow${side}`, windowsVirtualKeyCode: side === "Left" ? 37 : 39 });
  }

  /** Takes the place of what is selected in the field that has the focus. */
  async type(text: string): Promise<void> {
    await this.send("Input.insertText", { text });
  }

  /** What a part of the window looks like, always the same text for the same pixels. */
  async picture(clip: Clip): Promise<string> {
    const { data } = await this.send("Page.captureScreenshot", { format: "png", clip: { ...clip, scale: 1 } });
    return data as string;
  }

  private async strike(key: Record<string, unknown>): Promise<void> {
    await this.send("Input.dispatchKeyEvent", { ...key, type: "keyDown" });
    await this.send("Input.dispatchKeyEvent", { ...key, type: "keyUp" });
  }

  private send(method: string, params: Record<string, unknown> = {}): Promise<Record<string, unknown>> {
    this.sent += 1;
    const id = this.sent;
    return new Promise((done, fail) => {
      this.waiting.set(id, { done, fail });
      this.socket.send(JSON.stringify({ id, method, params }));
    });
  }

  private hear(message: Answer | Notice): void {
    if ("id" in message) {
      const caller = this.waiting.get(message.id);
      this.waiting.delete(message.id);
      if (message.error) caller?.fail(new Error(message.error.message));
      else caller?.done(message.result ?? {});
      return;
    }
    const { method, params } = message;
    const isError =
      method === "Runtime.exceptionThrown" ||
      (method === "Runtime.consoleAPICalled" && params.type === "error") ||
      (method === "Log.entryAdded" && (params.entry as { level: string }).level === "error");
    if (isError) this.complaints.push(JSON.stringify(params));
  }
}

async function end(starter: ChildProcess): Promise<void> {
  if (starter.exitCode !== null) return;
  starter.stdin?.end();
  await once(starter, "exit");
}
