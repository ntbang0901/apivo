import { type ReactNode, useEffect, useRef, useState } from 'react';
import { t } from '@/i18n';
import { Floating } from '@/ui/Floating';
import type { FocusedText } from './focused';
import styles from './SelectionBar.module.css';
import { isWorthy, SETTLE, textActions } from './textActions';

interface BarControl {
  /** Gọi mỗi khi đoạn đang chọn đổi. */
  look: () => void;
  hide: () => void;
  bar: ReactNode;
}

/**
 * Những việc làm được với đoạn vừa bôi chọn, hiện ngay cạnh ô. Thanh nút nằm sau ô nhập nên phím Tab
 * đi tới được.
 */
export function useSelectionBar(
  read: () => FocusedText | null,
  anchor: () => DOMRect | undefined,
): BarControl {
  const [field, setField] = useState<FocusedText | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const hide = () => {
    clearTimeout(timer.current);
    setField(null);
  };
  const look = () => {
    hide();
    const now = read();
    if (!now?.use || !textActions().length || !isWorthy(now.selected())) return;
    timer.current = setTimeout(() => setField(now), SETTLE);
  };
  const bar = field && (
    <Floating
      role="toolbar"
      aria-label={t('Với chữ đang chọn')}
      anchor={anchor}
      className={styles.bar}
      // Giữ con trỏ và đoạn chọn ở lại ô nhập.
      onPointerDown={(event) => event.preventDefault()}
      onMouseDown={(event) => event.preventDefault()}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === 'Escape') hide();
      }}
    >
      {textActions().map(({ id, icon: Icon, title, run }) => (
        <button
          key={id}
          type="button"
          className={styles.action}
          onClick={() => {
            hide();
            void run(field);
          }}
        >
          <Icon size={13} aria-hidden />
          {title()}
        </button>
      ))}
    </Floating>
  );
  return { look, hide, bar };
}
