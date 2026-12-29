import { type MouseEvent, type ReactNode, useEffect, useId, useLayoutEffect, useRef } from "react";

interface DialogProps {
  title: string;
  children: ReactNode;
  /**
   * Mark the one that loses nothing with `data-autofocus`, or Enter presses the first. React's own
   * `autoFocus` comes too early: before the dialog opens, nothing in it can have the focus.
   */
  actions: ReactNode;
  /** Called for Escape. Leave out when the user has to choose. */
  onCancel?(): void;
  /** For more than a question. */
  width?: "medium" | "wide";
}

/** A modal dialog. The browser keeps the focus inside and gives it back afterwards. */
export function Dialog({ title, children, actions, onCancel, width }: DialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const focusDefault = () => dialog.current?.querySelector<HTMLElement>("[data-autofocus]")?.focus();
  const show = () => {
    const element = dialog.current;
    if (!element || element.open) return;
    element.showModal();
    focusDefault();
  };
  const isNew = useRef(true);
  // A double click can begin on what was there before. Its second half is not meant for this dialog.
  const dropRestOfDoubleClick = (event: MouseEvent) => {
    if (event.detail < 2) isNew.current = false;
    if (!isNew.current) return;
    event.preventDefault();
    event.stopPropagation();
  };
  // The browser gives the focus back only as long as the dialog is still in the document when it closes.
  useLayoutEffect(() => {
    show();
    const element = dialog.current;
    return () => element?.close();
  }, []);
  // A button that is disabled while it works loses the focus.
  useEffect(() => {
    if (!dialog.current?.contains(document.activeElement)) focusDefault();
  });
  return (
    <dialog
      ref={dialog}
      className={width ? `ui-dialog ui-dialog-${width}` : "ui-dialog"}
      aria-labelledby={titleId}
      onClickCapture={dropRestOfDoubleClick}
      onCancel={(event) => {
        event.preventDefault();
        onCancel?.();
      }}
      // The browser closes the dialog all the same when Escape is pressed again.
      onClose={show}
    >
      <h2 id={titleId}>{title}</h2>
      <div className="ui-dialog-body">{children}</div>
      <footer className="ui-dialog-actions">{actions}</footer>
    </dialog>
  );
}
