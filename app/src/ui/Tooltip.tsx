import { Tooltip as Base } from '@base-ui/react/tooltip';
import type { ComponentProps, ReactElement, ReactNode } from 'react';
import { Kbd } from './Kbd';
import styles from './Tooltip.module.css';

interface Shown {
  content: ReactNode;
  shortcut?: string | undefined;
  side?: 'top' | 'bottom' | 'left' | 'right' | undefined;
}

interface Props extends Shown {
  children: ReactElement;
}

/** Only one tooltip shows at a time, so the whole app shares one: a tooltip per button costs memory. */
const shared = Base.createHandle<Shown>();

export function TooltipProvider({ children, ...delays }: ComponentProps<typeof Base.Provider>) {
  return (
    <Base.Provider {...delays}>
      {children}
      {/* The label opening when the button gets focus may cover the button below: clicks must pass through. */}
      <Base.Root handle={shared} disableHoverablePopup>
        {({ payload }) => (
          <Base.Portal>
            <Base.Positioner
              side={payload?.side ?? 'bottom'}
              sideOffset={6}
              className={styles.positioner}
            >
              <Base.Popup className={styles.popup}>
                {payload?.content}
                {payload?.shortcut && <Kbd keys={payload.shortcut} />}
              </Base.Popup>
            </Base.Positioner>
          </Base.Portal>
        )}
      </Base.Root>
    </Base.Provider>
  );
}

/** Attached to the child itself, with no wrapper element. */
export function Tooltip({ content, shortcut, side, children }: Props) {
  if (!content) return children;
  return (
    <Base.Trigger
      handle={shared}
      payload={{ content, shortcut, side }}
      render={children as ReactElement<Record<string, unknown>>}
    />
  );
}
