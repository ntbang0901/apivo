import { type RefObject, useEffect, useRef, useState } from 'react';
import { t } from '@/i18n';
import { Floating } from '@/ui/Floating';
import { replaceText } from './replaceText';
import styles from './SelectionBar.module.css';
import {
  isWorthy,
  keepSelected,
  runTextAction,
  SETTLE,
  type Selected,
  textActions,
} from './textActions';

/** Theo dõi đoạn đang bôi chọn trong ô nhập. */
export function useSelected(input: RefObject<HTMLTextAreaElement | null>, readOnly: boolean) {
  const [selected, setSelected] = useState<Selected | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const hide = () => {
    clearTimeout(timer.current);
    setSelected(null);
  };
  const look = () => {
    hide();
    const field = input.current;
    if (!field || readOnly || !textActions().length) return;
    const { selectionStart: from, selectionEnd: to, value } = field;
    const text = value.slice(from, to);
    const next: Selected | null = isWorthy(text)
      ? {
          text,
          replace: (next) => {
            // Ô có thể đã sang nội dung khác trong lúc hộp thoại mở.
            const isSame = field.isConnected && field.value.slice(from, to) === text;
            if (isSame) replaceText(field, from, to, next);
          },
        }
      : null;
    keepSelected(next);
    if (next) timer.current = setTimeout(() => setSelected(next), SETTLE);
  };
  return { selected, look, hide };
}

interface Props {
  selected: Selected;
  anchor: () => DOMRect | undefined;
  onDone: () => void;
}

/** Những việc làm được với đoạn vừa bôi chọn. Nằm sau ô nhập nên phím Tab đi tới được. */
export function SelectionBar({ selected, anchor, onDone }: Props) {
  return (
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
        if (event.key === 'Escape') onDone();
      }}
    >
      {textActions().map((action) => (
        <button
          key={action.id}
          type="button"
          className={styles.action}
          onClick={() => {
            onDone();
            void runTextAction(action, selected);
          }}
        >
          <action.icon size={13} aria-hidden />
          {action.title()}
        </button>
      ))}
    </Floating>
  );
}
