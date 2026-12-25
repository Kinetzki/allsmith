import { useEffect, useId, useRef, useState } from "react";

import { LONGEST_TEXT } from "../../../shared/model/limits";
import { Button, Dialog, TextInput } from "../../../shared/ui";
import { correct } from "../corrections";
import type { OpenPage } from "../model/open";
import { useNetNames } from "../useNetNames";

interface RenameNetProps {
  open: OpenPage;
  net: string;
}

/** Changes the name wherever it stands, while a field changes it in one place only (A183). */
export function RenameNet({ open, net }: RenameNetProps) {
  const [isAsking, setAsking] = useState(false);
  return (
    <div className="ui-chooser">
      <Button onClick={() => setAsking(true)}>Rename the net…</Button>
      {isAsking && <RenameNetDialog open={open} net={net} onClose={() => setAsking(false)} />}
    </div>
  );
}

function RenameNetDialog({ open, net, onClose }: RenameNetProps & { onClose(): void }) {
  const form = useRef<HTMLFormElement>(null);
  const id = useId();
  const [name, setName] = useState(net);
  const [refusal, setRefusal] = useState<string>();
  const [isSent, setSent] = useState(false);
  useEffect(() => form.current?.querySelector("input")?.select(), []);

  const rename = async () => {
    const wanted = name.trim();
    if (isSent) return;
    if (!wanted) return setRefusal("Enter a name.");
    if (wanted === net) return onClose();
    setSent(true);
    const step = { type: "rename_net", from: net, to: wanted, joins: false } as const;
    const reason = await correct(open.circuit.id, [step], "Rename net");
    setSent(false);
    if (reason === undefined) onClose();
    else setRefusal(reason);
  };

  return (
    <Dialog
      title="Rename the net"
      onCancel={onClose}
      actions={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button type="submit" form={id} variant="primary">
            Rename
          </Button>
        </>
      }
    >
      <form
        ref={form}
        id={id}
        onSubmit={(event) => {
          event.preventDefault();
          void rename();
        }}
      >
        <TextInput
          label="New name"
          value={name}
          onChange={(typed) => {
            setName(typed);
            setRefusal(undefined);
          }}
          maxLength={LONGEST_TEXT}
          suggestions={useNetNames(open)}
          hint="It changes wherever the net is named in this circuit."
          error={refusal}
        />
      </form>
    </Dialog>
  );
}
