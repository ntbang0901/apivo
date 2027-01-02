import { Dialog as Base } from '@base-ui/react/dialog';
import clsx from 'clsx';
import { X } from 'lucide-react';
import {
  type FocusEvent,
  type FormEvent,
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from 'react';
import { t } from '@/i18n';
import { Button, IconButton } from './Button';
import styles from './Dialog.module.css';
import { dismissing } from './dismiss';
import { actingElement } from './pressed';

interface Props {
  title: string;
  description?: ReactNode;
  onClose: () => void;
  /**
   * The corner close button and Escape do this instead of `onClose`, when closing is not exactly cancelling.
   */
  onDismiss?: (() => void) | undefined;
  /** With `onSubmit` the whole dialog is a form, and Enter presses the primary button. */
  onSubmit?: (() => void) | undefined;
  submitLabel?: string;
  /** The longest text the primary button may come to have, so the buttons beside it stay put. */
  submitRoom?: string | undefined;
  /** The close button's text when closing is not cancelling. */
  cancelLabel?: string;
  submitDisabled?: boolean;
  /**
   * The button deserving focus is not there or locked, for example waiting for content or writing: once
   * pressable, move focus there.
   */
  waiting?: boolean;
  danger?: boolean;
  busy?: boolean;
  /** A secondary button at the left of the button row. */
  extra?: ReactNode;
  size?: 'sm' | 'md' | 'lg' | 'full';
  /** Fixed height, so the dialog holds still however long the list inside. */
  tall?: boolean;
  /** Clicking outside does not close, for waiting work that would have to restart if closed by mistake. */
  steady?: boolean;
  /** The content handles its own padding, for example a full-width table. */
  flush?: boolean;
  /** Keys typed anywhere in the dialog, including button row and title, are places `children` cannot hear. */
  onKeyDown?: ((event: KeyboardEvent) => void) | undefined;
  children?: ReactNode;
}

// A Base UI select brings a hidden input; focusing it drops the keyboard outside the dialog.
const FIELD = 'input:not([type="checkbox"], [type="hidden"], [aria-hidden]), textarea';

/**
 * The first focus when the dialog opens: the place with `data-first-focus`, the first input, then the primary
 * button. Not left to Base UI, which picks the corner close button.
 */
function firstFocus(popup: HTMLElement | null, danger: boolean): HTMLElement | null {
  const find = (selector: string) => popup?.querySelector<HTMLElement>(selector) ?? null;
  return (
    find('[data-first-focus]') ??
    find(`[data-body] :is(${FIELD})`) ??
    find(danger ? '[data-cancel]' : '[type="submit"]:not(:disabled)') ??
    popup
  );
}

/** What opened each dialog, for the ones that one dialog opens right as it closes. */
const openers = new WeakMap<Element, Element | null>();

function stillThere(opener: Element | null): HTMLElement | null {
  let from: Element | null | undefined = opener;
  while (from && !from.isConnected) {
    const dialog: Element | null = from.closest('[data-dialog]');
    from = dialog && openers.get(dialog);
  }
  return from instanceof HTMLElement && from !== document.body ? from : null;
}

export function Dialog({
  title,
  description,
  onClose,
  onDismiss = onClose,
  onSubmit,
  submitLabel,
  submitRoom,
  cancelLabel,
  submitDisabled,
  waiting,
  danger = false,
  busy,
  extra,
  size = 'sm',
  tall = false,
  steady = false,
  flush,
  onKeyDown,
  children,
}: Props) {
  const popup = useRef<HTMLDivElement>(null);
  // Read before the content mounts: a field with `autoFocus` takes focus before Base UI looks, which
  // then remembers that field as the place to return to.
  const [opener] = useState(actingElement);
  // Not in an effect: the box is drawn after this component, so there would be nothing to note yet.
  const place = useCallback(
    (box: HTMLDivElement | null) => {
      popup.current = box;
      if (box) openers.set(box, opener);
    },
    [opener],
  );
  const returnTo = () => {
    const now = document.activeElement;
    const isElsewhere = now && now !== document.body && !popup.current?.contains(now);
    if (isElsewhere) return false;
    const target = stillThere(opener);
    if (!target) return true;
    // Base UI would take the focus from a dialog that opens in the same step, so look again first.
    queueMicrotask(() => {
      if (document.activeElement === document.body) target.focus({ preventScroll: true });
    });
    return false;
  };
  const notYet = submitDisabled || waiting || busy;
  // When the dialog opens with the primary button faded or absent nothing takes keys yet; move there once it
  // exists. A focused button that locks makes the browser drop focus outside the dialog, and WebKit takes it
  // from a button pressed with the mouse; give it back the same way, also once the work is done.
  useEffect(() => {
    const at = document.activeElement;
    if (!notYet && (at === popup.current || at === document.body)) {
      firstFocus(popup.current, danger)?.focus();
    }
  }, [notYet, danger]);
  // Base UI picks the focus target and moves a frame later. A primary button becoming pressable in that gap
  // leaves focus on the dialog, and Enter does nothing. Once the user went somewhere, stop, so the backdrop
  // can still be clicked.
  const isSettled = useRef(false);
  const settle = (event: FocusEvent) => {
    if (event.target !== popup.current) isSettled.current = true;
    else if (!isSettled.current && !notYet) firstFocus(popup.current, danger)?.focus();
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    // The dialog is in the React tree of whoever opened it; do not let an outer form receive this event too.
    event.stopPropagation();
    if (!submitDisabled && !busy) onSubmit?.();
  };
  const body = (
    <>
      <header className={styles.header}>
        <Base.Title className={styles.title}>{title}</Base.Title>
        <IconButton label={t('Close')} icon={X} size="sm" onClick={onDismiss} />
      </header>
      {description && (
        <Base.Description className={styles.description}>{description}</Base.Description>
      )}
      {(children || tall) && (
        <div data-body={flush ? 'flush' : ''} className={clsx(styles.body, flush && styles.flush)}>
          {children}
        </div>
      )}
      {(onSubmit || extra) && (
        <footer className={styles.footer}>
          <div className={styles.extra}>{extra}</div>
          {onSubmit && (
            <>
              <Button data-cancel onClick={onClose}>
                {cancelLabel ?? t('Cancel')}
              </Button>
              <Button
                type="submit"
                variant={danger ? 'danger' : 'primary'}
                disabled={submitDisabled}
                busy={busy ?? false}
              >
                <span className={styles.label} data-room={submitRoom}>
                  {submitLabel ?? t('Done')}
                </span>
              </Button>
            </>
          )}
        </footer>
      )}
    </>
  );
  return (
    <Base.Root open onOpenChange={dismissing(onDismiss)} disablePointerDismissal={steady}>
      <Base.Portal>
        <Base.Backdrop className={styles.backdrop} />
        <Base.Popup
          data-dialog
          ref={place}
          onKeyDown={onKeyDown}
          initialFocus={() => firstFocus(popup.current, danger)}
          finalFocus={returnTo}
          onFocus={settle}
          className={clsx(styles.popup, styles[size], tall && styles.tall)}
        >
          {onSubmit ? (
            <form className={styles.frame} onSubmit={submit}>
              {body}
            </form>
          ) : (
            <div className={styles.frame}>{body}</div>
          )}
        </Base.Popup>
      </Base.Portal>
    </Base.Root>
  );
}
