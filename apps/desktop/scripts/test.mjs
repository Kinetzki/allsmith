// Vitest loads itself twice and fails every test when the terminal is in `c:\` instead of `C:\`,
// which is how VS Code opens one. So it is started from the folder's real name.
import { spawnSync } from "node:child_process";
import { realpathSync } from "node:fs";
import { join } from "node:path";

const root = realpathSync.native(join(import.meta.dirname, ".."));
const vitest = join(root, "node_modules/vitest/vitest.mjs");
const { status, error } = spawnSync(process.execPath, [vitest, "run", ...process.argv.slice(2)], { cwd: root, stdio: "inherit" });
if (error) throw error;
process.exit(status ?? 1);
