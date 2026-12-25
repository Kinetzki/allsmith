import { resultInWords } from "../../../shared/model/routing";
import { dismissRouting, useRouting } from "../../../shared/state/routing";
import { IconButton } from "../../../shared/ui";

/** What the last job has done, until the user has read it. */
export function RouterResult() {
  const report = useRouting((state) => state.report);
  if (!report) return null;
  return (
    <section className="bd-options bd-router bd-result" aria-label="Router">
      <div role="status">
        {resultInWords(report).map((words) => (
          <p key={words}>{words}</p>
        ))}
      </div>
      <IconButton icon="close" label="Close" onClick={dismissRouting} />
    </section>
  );
}
