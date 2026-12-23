import * as cases from "./cases.js";
import { openViewport } from "./harness.js";

const parameters = new URLSearchParams(location.search);

let result;
try {
  const opened = await openViewport(parameters.get("backend"));
  result = await cases[parameters.get("case")](opened);
} catch (error) {
  result = { error: `${error?.stack ?? error}` };
}
await fetch("/result", { method: "POST", body: JSON.stringify(result) });
document.title = "done";
