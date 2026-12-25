import { Icon } from "../shared/icons/Icon";
import { useSession } from "../shared/state/session";
import { Button, IconButton } from "../shared/ui";
import { ask, dismissNotice, type NoticeAction, useShell } from "./shell";

const ICONS = { error: "error", warning: "warning", info: "check" } as const;

export function NoticeBar() {
  const notice = useShell((state) => state.notice);
  const isUnprotected = useSession((state) => state.snapshot?.unprotected);
  const isDamaged = useSession((state) => state.project?.recovery === "damaged");
  return (
    <>
      {isUnprotected && (
        <div className="ap-notice ap-notice-warning" role="alert">
          <Icon name="warning" />
          {isDamaged ? (
            <>
              <p>Your work is not protected against a crash and cannot be saved while a damaged recovery record is kept.</p>
              <Button onClick={() => ask({ type: "recovery" })}>Discard the record…</Button>
            </>
          ) : (
            <p>Your unsaved work could not be written down for recovery after a crash. Save soon.</p>
          )}
        </div>
      )}
      {notice && (
        <div className={`ap-notice ap-notice-${notice.tone}`} role={notice.tone === "info" ? "status" : "alert"}>
          <Icon name={ICONS[notice.tone]} />
          <p>{notice.text}</p>
          {notice.action && <NoticeButton {...notice.action} />}
          <IconButton icon="close" label="Dismiss" onClick={dismissNotice} />
        </div>
      )}
    </>
  );
}

/** Whoever follows a message has read it. */
function NoticeButton({ label, run }: NoticeAction) {
  const follow = () => {
    dismissNotice();
    run();
  };
  return <Button onClick={follow}>{label}</Button>;
}
