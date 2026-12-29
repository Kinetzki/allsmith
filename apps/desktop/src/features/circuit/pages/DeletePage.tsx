import { useState } from "react";

import type { Circuit, Page } from "../../../shared/contract";
import { DeleteButton } from "../../../shared/ui";
import { change } from "../changes";
import { componentsOn } from "./componentsOn";
import { DeletePageDialog } from "./DeletePageDialog";

/** Asks first when components stand on the page (A235). The only one of a circuit stays (A203). */
export function DeletePage({ circuit, page }: { circuit: Circuit; page: Page }) {
  const [isAsking, setAsking] = useState(false);
  const isOnly = circuit.pages.length === 1;
  const remove = () => void change(circuit.id, [{ type: "delete_page", page: page.id }], "Delete page");
  return (
    <>
      <DeleteButton
        label="Delete page"
        title={isOnly ? "The only page cannot be deleted" : "Delete page"}
        disabled={isOnly}
        onDelete={() => (componentsOn(circuit, page).length > 0 ? setAsking(true) : remove())}
      />
      {isAsking && (
        <DeletePageDialog
          circuit={circuit}
          page={page}
          onCancel={() => setAsking(false)}
          onDelete={() => {
            setAsking(false);
            remove();
          }}
        />
      )}
    </>
  );
}
