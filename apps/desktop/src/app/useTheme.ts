import { useEffect } from "react";

import type { Theme } from "../shared/contract";

const DARK = "(prefers-color-scheme: dark)";

export function useTheme(theme: Theme | undefined): void {
  useEffect(() => {
    const system = window.matchMedia(DARK);
    const show = () => {
      const isDark = theme === "dark" || (theme !== "light" && system.matches);
      document.documentElement.dataset.theme = isDark ? "dark" : "light";
    };
    show();
    system.addEventListener("change", show);
    return () => system.removeEventListener("change", show);
  }, [theme]);
}
