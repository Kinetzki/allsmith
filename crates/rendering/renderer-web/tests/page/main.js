import { openViewport } from "./harness.js";

const parameters = new URLSearchParams(location.search);

let result;
try {
  const cases = await import(`./${parameters.get("script")}.js`);
  const opened = await openViewport(cases.View, parameters.get("backend"));
  result = await cases[parameters.get("case")](opened);
} catch (error) {
  result = { error: `${error?.stack ?? error}` };
}
await fetch("/result", { method: "POST", body: JSON.stringify(result) });
document.title = "done";
