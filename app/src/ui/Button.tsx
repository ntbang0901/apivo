import clsx from 'clsx';
import type { LucideIcon } from 'lucide-react';
import type { ComponentProps, ReactNode } from 'react';
import styles from './Button.module.css';
import { useBusy } from './delay';
import { Spinner } from './Spinner';
import { Tooltip } from './Tooltip';

type Size = 'sm' | 'md';

/** 1.2 px strokes at every size, so icons do not look bolder than the text beside them. */
const THIN = { strokeWidth: 1.2, absoluteStrokeWidth: true };

interface ButtonProps extends ComponentProps<'button'> {
  variant?: 'default' | 'primary' | 'ghost' | 'danger';
  size?: Size;
  icon?: LucideIcon;
  /** Busy: locks the button and replaces the icon with a spinner. */
  busy?: boolean;
  /** A shortcut like `Mod+S`, shown on hover. */
  shortcut?: string | undefined;
  /**
   * Not pressable yet, for a reason that is not obvious. The button fades but still takes keys, and hovering
   * or tabbing shows why.
   */
  unavailable?: string | undefined;
}

export function Button({
  variant = 'default',
  size = 'md',
  icon: Icon,
  busy = false,
  shortcut,
  unavailable,
  disabled,
  className,
  children,
  onClick,
  ...rest
}: ButtonProps) {
  const pixels = size === 'sm' ? 14 : 15;
  const spins = useBusy(busy);
  // `disabled` would drop the keyboard on the page the moment the work starts, so a busy button only
  // refuses to be pressed.
  const isLocked = busy || Boolean(unavailable);
  // Without an icon to replace, the spinner covers the words, so the button keeps its width and the
  // ones beside it stay put.
  const isCovered = spins && !Icon;
  const button = (
    <button
      type="button"
      className={clsx(
        styles.button,
        styles[variant],
        size === 'sm' && styles.sm,
        isCovered && styles.covered,
        className,
      )}
      disabled={disabled}
      aria-disabled={isLocked || undefined}
      data-primary={variant === 'primary' || undefined}
      {...rest}
      onClick={isLocked ? (event) => event.preventDefault() : onClick}
    >
      {Icon &&
        (spins ? <Spinner size={pixels} instant /> : <Icon size={pixels} {...THIN} aria-hidden />)}
      {children}
      {isCovered && (
        <span className={styles.cover}>
          <Spinner size={pixels} instant />
        </span>
      )}
    </button>
  );
  if (!shortcut && !unavailable) return button;
  return (
    <Tooltip content={unavailable ?? children} shortcut={unavailable ? undefined : shortcut}>
      {button}
    </Tooltip>
  );
}

interface IconButtonProps extends Omit<ComponentProps<'button'>, 'children'> {
  /** Read to screen reader users, and shown on hover. */
  label: string;
  icon: LucideIcon;
  size?: Size;
  active?: boolean;
  /** A shortcut like `Mod+S`, shown beside the name. */
  shortcut?: string | undefined;
  tooltip?: ReactNode;
}

export function IconButton({
  label,
  icon: Icon,
  size = 'md',
  active,
  shortcut,
  tooltip,
  className,
  ...rest
}: IconButtonProps) {
  return (
    <Tooltip content={tooltip ?? label} shortcut={shortcut}>
      <button
        type="button"
        aria-label={label}
        aria-pressed={active}
        className={clsx(
          styles.button,
          styles.icon,
          size === 'sm' && styles.sm,
          active && styles.active,
          className,
        )}
        {...rest}
      >
        <Icon size={size === 'sm' ? 15 : 16} {...THIN} aria-hidden />
      </button>
    </Tooltip>
  );
}
