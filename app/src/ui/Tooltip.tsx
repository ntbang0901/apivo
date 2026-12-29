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
      {/* Nhãn mở ra khi nút nhận tiêu điểm, có thể đè lên nút bên dưới: phải để cú bấm đi xuyên qua. */}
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

/** Gắn vào chính phần tử con, không thêm thẻ bọc. */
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
