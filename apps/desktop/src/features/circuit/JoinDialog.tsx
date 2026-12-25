import { Button, Dialog } from "../../shared/ui";
import type { JoinQuestion } from "./editor";

/** A net has one name (A118), so that somebody has to choose when two become one. */
export function JoinDialog({ names, answer }: JoinQuestion) {
  const [first, second] = names;
  const cancel = () => answer(undefined);
  return (
    <Dialog
      title="Two nets become one"
      onCancel={cancel}
      actions={
        <>
          {names.map((name) => (
            <Button key={name} className="ci-name" title={name} onClick={() => answer(name)}>
              <span>{name}</span>
            </Button>
          ))}
          <Button variant="primary" data-autofocus onClick={cancel}>
            Cancel
          </Button>
        </>
      }
    >
      <p>
        This connects <strong>{first}</strong> with <strong>{second}</strong>. Which name does the net keep?
      </p>
    </Dialog>
  );
}
