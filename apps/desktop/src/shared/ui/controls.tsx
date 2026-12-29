import type { ButtonHTMLAttributes, MouseEvent, ReactNode } from "react";

import { Icon } from "../icons/Icon";
import type { IconName } from "../icons/paths";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon?: IconName;
  variant?: "plain" | "primary" | "danger" | "quiet";
}

export function Button({ icon, variant = "plain", children, className = "", ...rest }: ButtonProps) {
  return (
    <button type="button" className={`ui-button ui-button-${variant} ${className}`} {...rest}>
      {icon && <Icon name={icon} />}
      {children}
    </button>
  );
}

interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon: IconName;
  label: string;
  shortcut?: string;
  active?: boolean;
}

export function IconButton({ icon, label, shortcut, active, className = "", ...rest }: IconButtonProps) {
  return (
    <button
      type="button"
      className={`ui-icon-button ${className}`}
      aria-label={label}
      aria-pressed={active}
      title={shortcut ? `${label} (${shortcut})` : label}
      {...rest}
    >
      <Icon name={icon} />
    </button>
  );
}

/** Takes away one of several. The next one takes its place at once, and a double click must not take away both. */
export const oncePerDoubleClick =
  (takeAway: () => void) =>
  ({ detail }: MouseEvent): void => {
    if (detail < 2) takeAway();
  };

interface DeleteButtonProps extends Omit<IconButtonProps, "icon" | "onClick"> {
  onDelete(): void;
}

/** The trash of one of several. */
export const DeleteButton = ({ onDelete, ...rest }: DeleteButtonProps) => (
  <IconButton icon="delete" {...rest} onClick={oncePerDoubleClick(onDelete)} />
);

/** An icon with its name below, for the main toolbar. */
export function ToolButton({ icon, label, shortcut, active, ...rest }: IconButtonProps) {
  return (
    <button
      type="button"
      className="ui-tool-button"
      aria-pressed={active}
      title={shortcut ? `${label} (${shortcut})` : label}
      {...rest}
    >
      <Icon name={icon} size={18} />
      <span>{label}</span>
    </button>
  );
}

export function ErrorNote({ children }: { children: ReactNode }) {
  return (
    <p className="ui-error-note" role="alert">
      <Icon name="error" size={14} />
      <span>{children}</span>
    </p>
  );
}

export function Section({ title, actions, children }: { title: string; actions?: ReactNode; children: ReactNode }) {
  return (
    <section className="ui-section" aria-label={title}>
      <header className="ui-section-header">
        <h2>{title}</h2>
        {actions}
      </header>
      {children}
    </section>
  );
}
