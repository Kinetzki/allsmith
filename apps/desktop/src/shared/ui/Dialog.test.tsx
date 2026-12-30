import { act, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { expect, it, vi } from "vitest";

import { Button, Dialog } from ".";

function Asking({ onCancel }: { onCancel?: () => void }) {
  const [isOpen, setOpen] = useState(false);
  const close = () => setOpen(false);
  return (
    <>
      <Button onClick={() => setOpen(true)}>Ask</Button>
      {isOpen && (
        <Dialog title="Question" onCancel={onCancel ?? close} actions={<Button onClick={close}>Close</Button>}>
          Really?
        </Dialog>
      )}
    </>
  );
}

const escape = () =>
  act(() => void screen.getByRole("dialog").dispatchEvent(new Event("cancel", { cancelable: true })));

it.each([
  ["a button", () => fireEvent.click(screen.getByRole("button", { name: "Close" }))],
  ["Escape", escape],
])("a dialog that is closed by %s gives the focus back to where it was", (_, close) => {
  render(<Asking />);
  const opener = screen.getByRole("button", { name: "Ask" });
  opener.focus();
  fireEvent.click(opener);
  expect(document.activeElement?.textContent).toBe("Close");
  close();
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(document.activeElement).toBe(opener);
});

it("a dialog begins with its default control, and touches no other", () => {
  const onFocus = vi.fn();
  render(
    <Dialog title="Question" actions={<Button data-autofocus>Keep</Button>}>
      <input onFocus={onFocus} />
    </Dialog>,
  );
  expect(document.activeElement?.textContent).toBe("Keep");
  expect(onFocus).not.toHaveBeenCalled();
});

it("a double click that has opened a dialog presses nothing in it", () => {
  render(<Asking />);
  fireEvent.click(screen.getByRole("button", { name: "Ask" }), { detail: 1 });
  const close = screen.getByRole("button", { name: "Close" });
  fireEvent.click(close, { detail: 2 });
  expect(screen.getByRole<HTMLDialogElement>("dialog").open).toBe(true);
  fireEvent.click(close, { detail: 1 });
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("a double click that has closed a dialog presses nothing in the one below", () => {
  const onPress = vi.fn();
  function Below() {
    const [isOpen, setOpen] = useState(true);
    return (
      <>
        <Dialog title="Below" actions={<Button onClick={onPress}>Go on</Button>}>
          …
        </Dialog>
        {isOpen && (
          <Dialog title="On top" actions={<Button onClick={() => setOpen(false)}>OK</Button>}>
            …
          </Dialog>
        )}
      </>
    );
  }
  render(<Below />);
  const goOn = screen.getByRole("button", { name: "Go on" });
  fireEvent.click(goOn, { detail: 1 });
  expect(onPress).toHaveBeenCalledTimes(1);
  fireEvent.click(screen.getByRole("button", { name: "OK" }), { detail: 1 });
  expect(screen.queryByRole("button", { name: "OK" })).toBeNull();
  fireEvent.click(goOn, { detail: 2 });
  expect(onPress).toHaveBeenCalledTimes(1);
  fireEvent.click(goOn, { detail: 1 });
  fireEvent.click(goOn, { detail: 2 });
  expect(onPress, "both halves of its own").toHaveBeenCalledTimes(3);
});

it("a dialog stays open after Escape when whoever asks wants an answer", () => {
  const onCancel = vi.fn();
  render(<Asking onCancel={onCancel} />);
  fireEvent.click(screen.getByRole("button", { name: "Ask" }));
  escape();
  expect(onCancel).toHaveBeenCalledTimes(1);
  expect(screen.getByRole<HTMLDialogElement>("dialog").open).toBe(true);
});
