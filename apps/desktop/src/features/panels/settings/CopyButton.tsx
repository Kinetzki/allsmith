import { useState } from "react";

import { Button, ErrorNote, useAction } from "../../../shared/ui";

/** Puts the text on the clipboard, and says so as long as the text stays the same. */
export function CopyButton({ text, children }: { text: string; children: string }) {
  const [copied, setCopied] = useState<string>();
  const { failure, run } = useAction();
  const isCopied = copied === text;
  const copy = async () => {
    await navigator.clipboard.writeText(text);
    setCopied(text);
  };
  return (
    <>
      <Button icon={isCopied ? "check" : "copy"} onClick={() => void run(copy)}>
        {isCopied ? "Copied" : children}
      </Button>
      {failure && <ErrorNote>{failure.message}</ErrorNote>}
    </>
  );
}
