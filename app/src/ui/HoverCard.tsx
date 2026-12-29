import { Popover as Base } from '@base-ui/react/popover';
import { type ReactElement, type ReactNode, useRef, useState } from 'react';
import styles from './HoverCard.module.css';

interface Props {
  /** The card's name, for screen readers. */
  label: string;
  /** The button this card says more about. */
  children: ReactElement;
  /**
   * As a function it receives `close`, so a button in the card can take the user elsewhere without the card
   * covering it.
   */
  content: ReactNode | ((close: () => void) => ReactNode);
}

/**
 * The card opens on hover, Tab or click. Clicking keeps it until clicked again, clicking outside or Esc;
 * clicking by keyboard moves focus into the card. Unlike `Tooltip`, its text can be copied and its buttons
 * pressed.
 */
export function HoverCard({ label, children, content }: Props) {
  const [open, setOpen] = useState(false);
  const isHeld = useRef(false);
  // Focus arriving at the button because the card just closed, or during a mouse press, does not open it: the
  // former would reopen what was just closed, the latter is closed by that very click.
  const isQuiet = useRef(false);
  const popup = useRef<HTMLDivElement>(null);
  const hide = () => {
    isHeld.current = false;
    setOpen(false);
  };
  const close = () => {
    isQuiet.current = true;
    hide();
  };
  return (
    <Base.Root
      open={open}
      onOpenChange={(next, { reason }) => {
        if (reason === 'trigger-press') {
          if (open && isHeld.current) return hide();
          isHeld.current = true;
          setOpen(true);
          return;
        }
        // While moving by keyboard inside the card, the mouse passing the button and closing it would lose
        // the focus position.
        const isInUse = isHeld.current || popup.current?.querySelector(':focus-visible') != null;
        if (!next && isInUse && reason === 'trigger-hover') return;
        isQuiet.current = reason === 'escape-key';
        if (next) setOpen(true);
        else hide();
      }}
    >
      <Base.Trigger
        openOnHover
        delay={220}
        closeDelay={180}
        render={children as ReactElement<Record<string, unknown>>}
        onPointerDown={() => {
          isQuiet.current = true;
        }}
        onClick={({ detail }) => {
          isQuiet.current = false;
          // Wait for the card to draw before there is somewhere to move focus.
          if (detail === 0) requestAnimationFrame(() => firstControl(popup.current)?.focus());
        }}
        onFocus={({ currentTarget }) => {
          if (!isQuiet.current && currentTarget.matches(':focus-visible')) setOpen(true);
          isQuiet.current = false;
        }}
      />
      <Base.Portal>
        <Base.Positioner side="bottom" align="end" sideOffset={6} className={styles.positioner}>
          <Base.Popup ref={popup} aria-label={label} initialFocus={false} className={styles.popup}>
            {typeof content === 'function' ? content(close) : content}
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}

const firstControl = (box: HTMLElement | null) =>
  box?.querySelector<HTMLElement>('button:not(:disabled), [href], [tabindex="0"]');
