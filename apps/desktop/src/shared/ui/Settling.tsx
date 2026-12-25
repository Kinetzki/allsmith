/**
 * Says that the app is still at work on a board. Most boards take only a moment, so that it appears late
 * and does not flicker after every change.
 */
export function Settling() {
  return (
    <p className="ui-settling" role="status">
      Updating copper areas and checks…
    </p>
  );
}
