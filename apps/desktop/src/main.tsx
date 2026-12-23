import "./shared/theme/tokens.css";
import "./shared/theme/base.css";
import "./shared/ui/controls.css";
import "./shared/ui/surfaces.css";

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./app/App";

if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
  const { installDemo } = await import("./dev/demo");
  installDemo();
}

const root = document.getElementById("root");
if (!root) throw new Error("The page has no root element.");
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
