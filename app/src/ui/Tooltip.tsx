import { Tooltip as Base } from '@base-ui/react/tooltip';
import type { ReactElement, ReactNode } from 'react';
import { Kbd } from './Kbd';
import styles from './Tooltip.module.css';

interface Props {
  content: ReactNode;
  shortcut?: string | undefined;
  side?: 'top' | 'bottom' | 'left' | 'right';
  /** Chỉ hiện khi rê chuột, cho nơi mà con trỏ bàn phím tới rồi thì người dùng nhìn sang chỗ khác. */
  hoverOnly?: boolean;
  children: ReactElement;
}

export const TooltipProvider = Base.Provider;

/** Gắn vào chính phần tử con, không thêm thẻ bọc. */
export function Tooltip({ content, shortcut, side = 'bottom', hoverOnly, children }: Props) {
  if (!content) return children;
  return (
    // Nhãn mở ra khi nút nhận tiêu điểm, có thể đè lên nút bên dưới: phải để cú bấm đi xuyên qua.
    <Base.Root
      disableHoverablePopup
      onOpenChange={(_, details) => {
        if (hoverOnly && details.reason === 'trigger-focus') details.cancel();
      }}
    >
      <Base.Trigger render={children as ReactElement<Record<string, unknown>>} />
      <Base.Portal>
        <Base.Positioner side={side} sideOffset={6} className={styles.positioner}>
          <Base.Popup className={styles.popup}>
            {content}
            {shortcut && <Kbd keys={shortcut} />}
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
