import type { FlatTool } from "./tool";

/** As long as the user has to say something first, a click on the page or board does nothing. */
export const waitingFor = (hint: string): FlatTool => ({ hint, look: () => ({}), press: () => undefined });
