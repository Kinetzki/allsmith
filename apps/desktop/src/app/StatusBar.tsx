import { useSession } from "../shared/state/session";
import { unitSymbol } from "../shared/units/length";
import { ask, useShell } from "./shell";

export function StatusBar() {
  const { project, snapshot, pending } = useSession((state) => state);
  const isSwitching = useShell((state) => state.isSwitching);
  if (!project || !snapshot) return null;
  return (
    <footer className="ap-status">
      <span className="ap-folder" title={project.folder}>
        {project.folder}
      </span>
      {project.recovery === "damaged" && (
        <button type="button" className="ap-status-button" onClick={() => ask({ type: "recovery" })}>
          Recovery record damaged
        </button>
      )}
      <span className="ap-push" role="status">
        {pending > 0 || isSwitching ? "Working…" : snapshot.dirty ? "Unsaved changes" : "Saved"}
      </span>
      <span>Units: {unitSymbol(snapshot.project.units)}</span>
    </footer>
  );
}
