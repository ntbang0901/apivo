import { type KeyboardEvent, useRef, useState } from 'react';
import { t } from '@/i18n';
import styles from './RenameInput.module.css';

interface Props {
  name: string;
  /** `null` khi người dùng thôi không đổi. */
  onDone: (name: string | null) => void;
}

/** Ô đổi tên nằm ngay trong danh sách. Enter hoặc rời ô là nhận, Esc là thôi. */
export function RenameInput({ name, onDone }: Props) {
  const [text, setText] = useState(name);
  const isDone = useRef(false);
  const finish = (keep: boolean) => {
    // Enter làm ô mất focus, nên hàm này được gọi thêm một lần nữa.
    if (isDone.current) return;
    isDone.current = true;
    const next = text.trim();
    onDone(keep && next && next !== name ? next : null);
  };
  const finishByKey = ({ currentTarget }: KeyboardEvent<HTMLElement>, keep: boolean) => {
    finish(keep);
    // Ô này sắp biến mất và mang theo focus, nên phải trả lại cho danh sách để dùng phím tiếp được.
    currentTarget.closest<HTMLElement>('[tabindex]')?.focus();
  };
  return (
    <input
      // biome-ignore lint/a11y/noAutofocus: người dùng vừa bấm đổi tên
      autoFocus
      aria-label={t('New name')}
      className={styles.input}
      value={text}
      spellCheck={false}
      autoComplete="off"
      onFocus={(event) => event.target.select()}
      onChange={(event) => setText(event.target.value)}
      onBlur={() => finish(true)}
      onClick={(event) => event.stopPropagation()}
      onDoubleClick={(event) => event.stopPropagation()}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.nativeEvent.isComposing) return;
        if (event.key === 'Enter') finishByKey(event, true);
        if (event.key === 'Escape') finishByKey(event, false);
      }}
    />
  );
}
