import { useState } from 'react';
import styles from './InlineName.module.css';

interface Props {
  label: string;
  value: string;
  onRename: (name: string) => void;
}

/** A name edited in place: Enter or leaving the field renames, Esc gives up. */
export function InlineName({ label, value, onRename }: Props) {
  const [typed, setTyped] = useState<string | null>(null);
  return (
    <input
      aria-label={label}
      className={styles.name}
      value={typed ?? value}
      spellCheck={false}
      autoComplete="off"
      onChange={(event) => setTyped(event.target.value)}
      onBlur={() => {
        const next = typed?.trim();
        if (next && next !== value) onRename(next);
        setTyped(null);
      }}
      onKeyDown={(event) => {
        if (event.nativeEvent.isComposing) return;
        if (event.key === 'Enter') event.currentTarget.blur();
        if (event.key === 'Escape') setTyped(null);
      }}
    />
  );
}
