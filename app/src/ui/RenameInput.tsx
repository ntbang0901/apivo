import { type KeyboardEvent, useRef, useState } from 'react';
import { t } from '@/i18n';
import styles from './RenameInput.module.css';

interface Props {
  name: string;
  /** `null` when the user gives up renaming. */
  onDone: (name: string | null) => void;
}

/** A rename field right in the list. Enter or leaving accepts, Esc gives up. */
export function RenameInput({ name, onDone }: Props) {
  const [text, setText] = useState(name);
  const isDone = useRef(false);
  const finish = (keep: boolean) => {
    // Enter blurs the field, so this function is called once more.
    if (isDone.current) return;
    isDone.current = true;
    const next = text.trim();
    onDone(keep && next && next !== name ? next : null);
  };
  const finishByKey = ({ currentTarget }: KeyboardEvent<HTMLElement>, keep: boolean) => {
    finish(keep);
    // This field is about to vanish with the focus, so give it back to the list for keys to keep working.
    currentTarget.closest<HTMLElement>('[tabindex]')?.focus();
  };
  return (
    <input
      // biome-ignore lint/a11y/noAutofocus: the user just pressed rename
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
