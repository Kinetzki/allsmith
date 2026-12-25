import { sampleProject } from "../../src/dev/sample";
import type { OpenPage } from "../../src/features/circuit/model/open";
import type { ToolContext } from "../../src/features/circuit/tools/context";
import type { CircuitStep, Project } from "../../src/shared/contract";
import type { FlatTool, Look, Spot } from "../../src/shared/flat/tool";
import type { Vec2 } from "../../src/shared/geometry/vector";
import { standingAt } from "./drawing";
import { electronics, ITEMS } from "./electronics";

/** On the grid of 1.27 mm, as all of their pins are. */
export const AT_R1: Vec2 = [101.6, 101.6];
export const AT_R2: Vec2 = [127, 101.6];

/** Takes R1 and R2 of the sample there. */
export const standOnGrid = standingAt({ [ITEMS.r1]: AT_R1, [ITEMS.r2]: AT_R2 });

/** The main page of the sample, for what works without a window. R1 and R2 stand on the grid there. */
export function mainPage(prepare: (project: Project) => void = () => undefined): OpenPage {
  const project = { ...sampleProject(), ...electronics() };
  standOnGrid(project);
  prepare(project);
  const [circuit] = project.circuits;
  const [page] = circuit?.pages ?? [];
  if (!circuit || !page) throw new Error("The sample has no page.");
  return { project, circuit, page };
}

export const spot = (x: number, y: number, item?: string): Spot => ({ at: [x, y], item, perPixel: 0.1 });

/** Uses one tool as the pane does it. Every change is accepted. */
export class Handling<S> {
  readonly sent: { steps: CircuitStep[]; label: string }[] = [];

  constructor(
    private readonly make: (state: S, context: ToolContext<S>) => FlatTool,
    public state: S,
    private readonly open = mainPage(),
  ) {}

  get tool(): FlatTool {
    return this.make(this.state, {
      open: this.open,
      become: (next) => (this.state = next),
      send: (steps, label) => {
        this.sent.push({ steps, label });
        return Promise.resolve(1);
      },
    });
  }

  press(x: number, y: number, item?: string, isSecond = false): this {
    void this.tool.press?.(spot(x, y, item), isSecond);
    return this;
  }

  key(name: string, pointer?: Spot): this {
    const run = this.tool.keys?.[name];
    if (!run) throw new Error(`The tool does not know the key ${name}.`);
    void run(pointer);
    return this;
  }

  look = (x: number, y: number, item?: string): Look => this.tool.look(spot(x, y, item));
}
