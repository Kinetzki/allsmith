import { createStore, useStore } from "./store";

/** Rises with every request, because the same details can be wanted twice. */
const requests = createStore({ count: 0 });

/** Asks for the details of what is selected on the open page or board. */
export const openDetails = () => requests.set(({ count }) => ({ count: count + 1 }));

/** Tells whenever the user wants to see them. */
export const onDetailsWanted = (run: () => void): (() => void) => requests.subscribe(run);

export const useDetailsRequests = (): number => useStore(requests, ({ count }) => count);
