import { Popover as Base } from '@base-ui/react/popover';
import clsx from 'clsx';
import type { ComponentProps, ReactElement, ReactNode } from 'react';
import styles from './Popover.module.css';

interface Props {
  title: string;
  /** The name is only read to screen readers, and the content handles its own padding. */
  bare?: boolean;
  /** As wide as its content instead of the common size. */
  wide?: boolean;
  /** The button opening the panel. */
  trigger: ReactElement;
  children: ReactNode;
  align?: 'start' | 'center' | 'end';
  /** Only needed when something else can open this panel too, such as a shortcut. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
  /** Where the keyboard goes on closing, when not back to the button. */
  finalFocus?: ComponentProps<typeof Base.Popup>['finalFocus'];
}

/**
 * A small panel hung under a button, for a few choices taking effect at once without covering what is viewed.
 */
export function Popover({
  title,
  bare = false,
  wide = false,
  trigger,
  children,
  align = 'end',
  finalFocus,
  ...control
}: Props) {
  return (
    <Base.Root {...control}>
      <Base.Trigger render={trigger as ReactElement<Record<string, unknown>>} />
      <Base.Portal>
        <Base.Positioner className={styles.positioner} sideOffset={4} align={align}>
          <Base.Popup
            className={clsx(styles.popup, bare && styles.bare, wide && styles.wide)}
            {...(finalFocus !== undefined && { finalFocus })}
          >
            <Base.Title className={bare ? 'sr-only' : styles.title}>{title}</Base.Title>
            {children}
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
